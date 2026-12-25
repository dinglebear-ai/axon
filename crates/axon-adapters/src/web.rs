//! Web page/site/docs source adapter.
//!
//! Real acquisition (#298 Wave 1b): `discover` enumerates URLs itself (a
//! trivial single item for `Page`, caller-supplied or adapter-discovered URLs
//! for `Map`, or adapter-discovered URL candidates for `Site`/`Docs`) and
//! `acquire` fetches/renders each
//! changed item through the injected [`FetchProvider`]/[`RenderProvider`]
//! boundary — no
//! `manifest.jsonl`/`markdown_root` disk handoff from `axon-services` remains
//! on this path.

mod acquire;
pub(crate) mod binary;
mod fetch;
mod manifest_items;
mod metadata;
pub(crate) mod options;
pub(crate) mod pdf;
mod polite;
mod render;
mod retained_policy;
mod site_discovery;
mod stage_header;
use self::stage_header::stage_header;
mod url_parts;
mod vertical;
mod warc;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axon_api::source::*;
use uuid::Uuid;

use crate::adapter::{
    AcquisitionProgressSink, AcquisitionStreamSink, GeneratedArchive, Result, ReusePolicy,
    SourceAdapter, StreamedAcquisition,
};
use crate::boundary::{FetchProvider, RenderProvider};
use crate::capability::AdapterCapability;
use crate::providers::chrome_render::{ChromeRenderConfig, ChromeRenderProvider};
use crate::providers::http_fetch::{HttpFetchConfig, HttpFetchProvider};
use axon_core::config::Config;

use self::manifest_items::{map_urls_manifest_items, page_manifest_item};
use self::metadata::{manifest_metadata, web_source_document};

pub use self::retained_policy::RetainedUrlPolicy;
pub use self::warc::{WarcArchive, build_archive as build_warc_archive};
pub use crate::web_engine::scrape::map_scrape_payload;

pub const MODULE_NAME: &str = "web";

const ADAPTER_NAME: &str = "web";

#[derive(Clone)]
pub struct WebSourceAdapter {
    fetch: Arc<dyn FetchProvider>,
    render: Arc<dyn RenderProvider>,
    polite_hosts: polite::PoliteHosts,
}

impl WebSourceAdapter {
    pub fn new(fetch: Arc<dyn FetchProvider>, render: Arc<dyn RenderProvider>) -> Self {
        Self {
            fetch,
            render,
            polite_hosts: polite::PoliteHosts::default(),
        }
    }

    /// The providers this plan must use for every request.
    fn providers(
        &self,
        plan: &SourcePlan,
        discovering: bool,
    ) -> (Arc<dyn FetchProvider>, Arc<dyn RenderProvider>) {
        let values = &plan.route.validated_options.values;
        if !polite::needed(values) {
            return (self.fetch.clone(), self.render.clone());
        }
        let provider = Arc::new(polite::PoliteProvider::new(
            self.fetch.clone(),
            self.render.clone(),
            self.polite_hosts.clone(),
            values,
            discovering.then_some(plan.route.source.canonical_uri.as_str()),
        ));
        (provider.clone(), provider)
    }

    /// Construct the standalone read-only web adapter from runtime config.
    /// Production source indexing injects scheduler-wrapped providers from
    /// `axon-services`; utility projections such as summarize/diff use this
    /// constructor so their acquisition still crosses the adapter boundary.
    pub fn from_config(cfg: &Config) -> Self {
        let fetch: Arc<dyn FetchProvider> = Arc::new(HttpFetchProvider::new(HttpFetchConfig {
            timeout: Duration::from_millis(cfg.request_timeout_ms.unwrap_or(30_000)),
            max_bytes: cfg.max_page_bytes,
            user_agent: cfg.user_agent.clone(),
        }));
        let render: Arc<dyn RenderProvider> =
            Arc::new(ChromeRenderProvider::new(ChromeRenderConfig {
                max_concurrent_pages: Some(cfg.render_provider_concurrency),
                chrome_remote_url: cfg.chrome_remote_url.clone(),
                default_timeout_ms: cfg.request_timeout_ms,
                network_idle_timeout_secs: Some(cfg.chrome_network_idle_timeout_secs),
            }));
        Self::new(fetch, render)
    }

    /// Execute the canonical Page-scope acquisition prefix without publication.
    /// This is the retained read-only `scrape` projection: no ledger, vectors,
    /// graph, or artifacts are written by the adapter.
    pub async fn scrape_document(&self, plan: &SourcePlan) -> Result<SourceDocument> {
        if plan.route.scope != SourceScope::Page {
            return Err(ApiError::new(
                "adapter.web.scrape_scope",
                ErrorStage::Planning,
                "scrape projection requires web page scope",
            ));
        }
        let manifest = self.discover(plan).await?;
        let items = manifest.items;
        let added = items.len() as u64;
        let next_generation = SourceGenerationId::from(format!("gen_scrape_{}", Uuid::new_v4()));
        let diff = SourceManifestDiff {
            header: stage_header(
                plan.job_id,
                "web_scrape_diff",
                PipelinePhase::Diffing,
                items.len(),
            ),
            source_id: plan.route.source.source_id.clone(),
            previous_generation: None,
            next_generation,
            added: items,
            modified: Vec::new(),
            removed: Vec::new(),
            unchanged: Vec::new(),
            skipped: Vec::new(),
            failed: Vec::new(),
            counts: DiffCounts {
                added,
                modified: 0,
                removed: 0,
                unchanged: 0,
                skipped: 0,
                failed: 0,
            },
        };
        let mut acquisition = self.acquire(plan, &diff).await?;
        let warnings = std::mem::take(&mut acquisition.header.warnings);
        let normalized = self.normalize(plan, acquisition).await?;
        if let Some(mut document) = normalized.data.into_iter().next() {
            if !warnings.is_empty() {
                let warnings = warnings
                    .iter()
                    .map(|warning| {
                        serde_json::json!({"code": warning.code, "message": warning.message})
                    })
                    .collect::<Vec<_>>();
                document
                    .metadata
                    .insert("web_warnings".to_string(), warnings.into());
            }
            return Ok(document);
        }
        let Some(warning) = warnings.into_iter().next() else {
            return Err(ApiError::new(
                "adapter.web.scrape_empty",
                ErrorStage::Normalizing,
                "web page acquisition produced no document",
            ));
        };
        let mut error = ApiError::new(warning.code, ErrorStage::Fetching, warning.message);
        error.retryable = warning.retryable;
        Err(error)
    }

    async fn acquire_internal(
        &self,
        plan: &SourcePlan,
        diff: &SourceManifestDiff,
        progress: Option<&dyn AcquisitionProgressSink>,
    ) -> Result<SourceAcquisition> {
        validate_adapter(plan)?;
        if plan.route.scope == SourceScope::Map {
            return Ok(SourceAcquisition {
                header: stage_header(plan.job_id, "web_fetch", PipelinePhase::Fetching, 0),
                source_id: plan.route.source.source_id.clone(),
                generation: diff.next_generation.clone(),
                adapter: plan.route.adapter.clone(),
                scope: plan.route.scope,
                manifest: diff_manifest(plan, diff, Vec::new()),
                fetched_items: Vec::new(),
                artifacts: Vec::new(),
            });
        }

        let manifest_items: Vec<ManifestItem> = diff
            .added
            .iter()
            .chain(diff.modified.iter())
            .cloned()
            .collect();
        let (fetch, render) = self.providers(plan, false);
        let outcome =
            acquire::acquire_changed_items(plan, &manifest_items, fetch, render, progress).await?;

        let mut header = stage_header(
            plan.job_id,
            "web_fetch",
            PipelinePhase::Fetching,
            outcome.items.len(),
        );
        header.warnings = outcome.warnings;

        Ok(SourceAcquisition {
            header,
            source_id: plan.route.source.source_id.clone(),
            generation: diff.next_generation.clone(),
            adapter: plan.route.adapter.clone(),
            scope: plan.route.scope,
            manifest: diff_manifest(plan, diff, manifest_items),
            fetched_items: outcome.items,
            artifacts: Vec::new(),
        })
    }
}

#[async_trait]
impl SourceAdapter for WebSourceAdapter {
    fn name(&self) -> &'static str {
        ADAPTER_NAME
    }

    fn version(&self) -> &'static str {
        crate::adapter::SOURCE_ADAPTER_CONTRACT_VERSION
    }

    async fn capabilities(&self) -> Result<SourceAdapterCapability> {
        Ok(web_capability(self.version()).into())
    }

    async fn discover(&self, plan: &SourcePlan) -> Result<SourceManifest> {
        web_capability(self.version()).validate_scope(plan.route.scope)?;
        validate_adapter(plan)?;
        // Site enumeration is bounded upstream (sitemaps, llms.txt and anchors).
        // One page is part of the site inventory its source may already hold.
        // Only an explicit URL list is a complete inventory.
        let completeness = if plan.route.scope == SourceScope::Map
            && plan.route.validated_options.values.contains_key("map_urls")
        {
            InventoryCompleteness::Complete
        } else {
            InventoryCompleteness::Partial
        };
        let (fetch, render) = self.providers(plan, true);
        let (items, discovery_metadata) = match plan.route.scope {
            SourceScope::Map => {
                if plan.route.validated_options.values.contains_key("map_urls") {
                    (map_urls_manifest_items(plan)?, MetadataMap::new())
                } else {
                    let discovery =
                        site_discovery::manifest_items(plan, false, fetch, render).await?;
                    (discovery.items, discovery.metadata)
                }
            }
            SourceScope::Page => (
                vec![page_manifest_item(plan, fetch.as_ref()).await?],
                MetadataMap::new(),
            ),
            _ => {
                let discovery = site_discovery::manifest_items(plan, true, fetch, render).await?;
                (discovery.items, discovery.metadata)
            }
        };
        let mut metadata = manifest_metadata(plan);
        metadata.0.extend(discovery_metadata.0);
        let mut manifest = SourceManifest {
            source_id: plan.route.source.source_id.clone(),
            generation: SourceGenerationId::from("gen_web_discovery"),
            adapter: plan.route.adapter.clone(),
            scope: plan.route.scope,
            items,
            created_at: timestamp(),
            metadata,
        };
        manifest.set_inventory_completeness(completeness);
        Ok(manifest)
    }

    async fn acquire(
        &self,
        plan: &SourcePlan,
        diff: &SourceManifestDiff,
    ) -> Result<SourceAcquisition> {
        self.acquire_internal(plan, diff, None).await
    }

    async fn acquire_with_progress(
        &self,
        plan: &SourcePlan,
        diff: &SourceManifestDiff,
        progress: Option<&dyn AcquisitionProgressSink>,
    ) -> Result<SourceAcquisition> {
        self.acquire_internal(plan, diff, progress).await
    }

    async fn acquire_streaming(
        &self,
        plan: &SourcePlan,
        diff: &SourceManifestDiff,
        progress: Option<&dyn AcquisitionProgressSink>,
        sink: &dyn AcquisitionStreamSink,
    ) -> Result<()> {
        validate_adapter(plan)?;
        let manifest_items = diff
            .added
            .iter()
            .chain(diff.modified.iter())
            .cloned()
            .collect::<Vec<_>>();
        if plan.route.scope == SourceScope::Map
            || plan
                .route
                .validated_options
                .values
                .contains_key("warc_path")
            || manifest_items.is_empty()
        {
            let acquisition = self.acquire_with_progress(plan, diff, progress).await?;
            return sink
                .send(StreamedAcquisition {
                    ordinal: 0,
                    is_final: true,
                    items_attempted: manifest_items.len() as u64,
                    acquisition,
                })
                .await;
        }
        struct Sink<'a> {
            plan: &'a SourcePlan,
            diff: &'a SourceManifestDiff,
            manifest_items: &'a [ManifestItem],
            sink: &'a dyn AcquisitionStreamSink,
        }
        #[async_trait]
        impl acquire::StreamingItemSink for Sink<'_> {
            async fn send(&self, outcome: acquire::StreamedItemOutcome) -> Result<()> {
                let mut header = stage_header(
                    self.plan.job_id,
                    "web_fetch",
                    PipelinePhase::Fetching,
                    usize::from(outcome.item.is_some()),
                );
                header.warnings = outcome.warnings;
                let item = self.manifest_items[outcome.ordinal].clone();
                self.sink
                    .send(StreamedAcquisition {
                        ordinal: outcome.ordinal,
                        is_final: outcome.is_final,
                        items_attempted: 1,
                        acquisition: SourceAcquisition {
                            header,
                            source_id: self.plan.route.source.source_id.clone(),
                            generation: self.diff.next_generation.clone(),
                            adapter: self.plan.route.adapter.clone(),
                            scope: self.plan.route.scope,
                            manifest: diff_manifest(self.plan, self.diff, vec![item]),
                            fetched_items: outcome.item.into_iter().collect(),
                            artifacts: Vec::new(),
                        },
                    })
                    .await
            }
        }
        let (fetch, render) = self.providers(plan, false);
        acquire::acquire_changed_items_streaming(
            plan,
            &manifest_items,
            fetch,
            render,
            progress,
            &Sink {
                plan,
                diff,
                manifest_items: &manifest_items,
                sink,
            },
        )
        .await
    }

    fn supports_acquisition_prefetch(&self) -> bool {
        true
    }

    fn reuse_policy(&self) -> ReusePolicy {
        ReusePolicy::ConditionalRequest
    }

    fn wants_archive(&self, plan: &SourcePlan) -> bool {
        plan.route
            .validated_options
            .values
            .contains_key("warc_path")
    }

    async fn begin_archive(
        &self,
        plan: &SourcePlan,
    ) -> Result<Option<Box<dyn crate::SourceArchiveWriter>>> {
        if !self.wants_archive(plan) {
            return Ok(None);
        }
        let writer = tokio::task::spawn_blocking(warc::StreamingArchive::new)
            .await
            .map_err(|error| {
                ApiError::new(
                    "archive.worker_failed",
                    ErrorStage::Publishing,
                    error.to_string(),
                )
            })?
            .map_err(|error| {
                ApiError::new(
                    "archive.write_failed",
                    ErrorStage::Publishing,
                    error.to_string(),
                )
            })?;
        Ok(Some(Box::new(writer)))
    }

    async fn begin_archive_in(
        &self,
        plan: &SourcePlan,
        directory: &std::path::Path,
    ) -> Result<Option<Box<dyn crate::SourceArchiveWriter>>> {
        if !self.wants_archive(plan) {
            return Ok(None);
        }
        let directory = directory.to_path_buf();
        let writer =
            tokio::task::spawn_blocking(move || warc::StreamingArchive::new_in(&directory))
                .await
                .map_err(|error| {
                    ApiError::new(
                        "archive.worker_failed",
                        ErrorStage::Publishing,
                        error.to_string(),
                    )
                })?
                .map_err(|error| {
                    ApiError::new(
                        "archive.write_failed",
                        ErrorStage::Publishing,
                        error.to_string(),
                    )
                })?;
        Ok(Some(Box::new(writer)))
    }

    fn build_archive(
        &self,
        plan: &SourcePlan,
        items: &[AcquiredSourceItem],
    ) -> Option<GeneratedArchive> {
        if items.is_empty()
            || !plan
                .route
                .validated_options
                .values
                .contains_key("warc_path")
        {
            return None;
        }
        let archive = build_warc_archive(items);
        let mut metadata = MetadataMap::new();
        metadata.insert(
            "artifact_role".to_string(),
            serde_json::json!("source_archive"),
        );
        metadata.insert("archive_format".to_string(), serde_json::json!("warc-1.1"));
        Some(GeneratedArchive {
            kind: ArtifactKind::Warc,
            content_type: "application/warc".to_string(),
            bytes: archive.bytes,
            content_hash: archive.sha256,
            metadata,
        })
    }

    async fn normalize(
        &self,
        plan: &SourcePlan,
        acquisition: SourceAcquisition,
    ) -> Result<StageExecutionResult<Vec<SourceDocument>>> {
        validate_adapter(plan)?;
        let SourceAcquisition {
            source_id,
            generation,
            fetched_items,
            ..
        } = acquisition;
        let documents = fetched_items
            .into_iter()
            .map(|item| web_source_document(plan, &source_id, &generation, item))
            .collect::<Vec<_>>();
        Ok(StageExecutionResult {
            header: stage_header(
                plan.job_id,
                "web_normalize",
                PipelinePhase::Normalizing,
                documents.len(),
            ),
            data: documents,
        })
    }
}

fn web_capability(version: &str) -> AdapterCapability {
    AdapterCapability::new(
        AdapterRef {
            name: ADAPTER_NAME.to_string(),
            version: version.to_string(),
        },
        SourceKind::Web,
        SourceScope::Page,
    )
    .with_scope(SourceScope::Site)
    .with_scope(SourceScope::Docs)
    .with_scope(SourceScope::Map)
}

fn diff_manifest(
    plan: &SourcePlan,
    diff: &SourceManifestDiff,
    items: Vec<ManifestItem>,
) -> SourceManifest {
    SourceManifest {
        source_id: plan.route.source.source_id.clone(),
        generation: diff.next_generation.clone(),
        adapter: plan.route.adapter.clone(),
        scope: plan.route.scope,
        items,
        created_at: timestamp(),
        metadata: manifest_metadata(plan),
    }
}

fn validate_adapter(plan: &SourcePlan) -> Result<()> {
    if plan.route.adapter.name == ADAPTER_NAME {
        return Ok(());
    }
    Err(ApiError::new(
        "adapter.web.mismatch",
        ErrorStage::Routing,
        "route selected a different adapter",
    )
    .with_context("adapter", plan.route.adapter.name.clone()))
}

pub(crate) fn timestamp() -> Timestamp {
    Timestamp(chrono::Utc::now().to_rfc3339())
}
