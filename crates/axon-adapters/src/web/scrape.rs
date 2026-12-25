//! Read-only projection of one web page.

use axon_api::source::*;
use uuid::Uuid;

use super::WebSourceAdapter;
use super::stage_header::stage_header;
use crate::adapter::{Result, SourceAdapter};

impl WebSourceAdapter {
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
}
