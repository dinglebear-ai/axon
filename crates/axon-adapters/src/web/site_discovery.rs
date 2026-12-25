//! In-memory URL discovery for `Map`, `Site`, and `Docs` web scopes.
//!
//! The web engine's map lane owns sitemap, `llms.txt`, and bounded root-anchor
//! URL enumeration. The adapter converts that result directly
//! into canonical manifest items; crawl output directories and
//! `manifest.jsonl` are not part of this contract.

use std::sync::Arc;

use axon_api::source::*;

use crate::adapter::Result;
use crate::boundary::{FetchProvider, RenderProvider};
use crate::providers::http_fetch::redirects::excluded_host;

use super::manifest_items::web_manifest_item;
use super::options::{build_discovery_config, exclude_hosts};
use super::url_parts::WebUrlParts;

pub(super) struct ManifestDiscovery {
    pub(super) items: Vec<ManifestItem>,
    pub(super) metadata: MetadataMap,
}

fn finalize_items(
    mut items: Vec<ManifestItem>,
    limit: usize,
    start_key: Option<&str>,
) -> Vec<ManifestItem> {
    // Representation preference belongs in the discovery engine, where the
    // provenance of llms.txt URLs is still known. At this boundary, a .md URL
    // discovered independently is not sufficient evidence that an extensionless
    // route is a duplicate.
    items.sort_by(|left, right| left.source_item_key.cmp(&right.source_item_key));
    items.dedup_by(|left, right| left.source_item_key == right.source_item_key);
    // The page the caller asked for comes first, so that neither this cap nor
    // the source item limit applied later can drop it.
    let start = items
        .iter()
        .position(|item| Some(item.source_item_key.0.as_str()) == start_key);
    if let Some(start) = start {
        items[..=start].rotate_right(1);
    }
    items.truncate(limit);
    items
}

fn discovery_start_url(plan: &SourcePlan) -> String {
    let canonical = &plan.route.source.canonical_uri;
    let Ok(raw) = url::Url::parse(plan.request.source.trim()) else {
        return canonical.clone();
    };
    let Ok(mut resolved) = url::Url::parse(canonical) else {
        return canonical.clone();
    };
    if raw.path().ends_with('/')
        && raw.path() != "/"
        && !resolved.path().ends_with('/')
        && raw.path().trim_end_matches('/') == resolved.path()
    {
        let directory_path = format!("{}/", resolved.path());
        resolved.set_path(&directory_path);
        return resolved.to_string();
    }
    canonical.clone()
}

pub(super) async fn manifest_items(
    plan: &SourcePlan,
    refresh_content: bool,
    fetch: Arc<dyn FetchProvider>,
    render: Arc<dyn RenderProvider>,
) -> Result<ManifestDiscovery> {
    let start_url = discovery_start_url(plan);
    let cfg = build_discovery_config(plan);
    let mut provider_metadata = MetadataMap::new();
    copy_provider_execution_metadata(&plan.request.metadata, &mut provider_metadata);
    let result = crate::web_engine::engine::discover_site_urls_with_metadata(
        &cfg,
        &start_url,
        fetch,
        render,
        &provider_metadata,
    )
    .await
    .map_err(|err| {
        ApiError::new(
            "adapter.web.discovery_failed",
            ErrorStage::Discovering,
            err.to_string(),
        )
    })?;

    let refresh_version = refresh_content
        .then(|| format!("web-discovery:{}:{}", plan.job_id.0, super::timestamp().0));
    let mut urls = result.urls;
    let excluded = exclude_hosts(&plan.route.validated_options.values);
    urls.retain(|url| excluded_host(url, &excluded).is_none());
    if refresh_content {
        urls.push(start_url.clone());
    }

    let mut items = Vec::with_capacity(urls.len());
    for url in urls {
        let web = WebUrlParts::parse(&url)?;
        let mut item = web_manifest_item(plan, &web, None, None, None);
        item.version = refresh_version.clone();
        items.push(item);
    }
    let items = finalize_items(
        items,
        crate::web_engine::engine::sitemap::sitemap_url_limit(&cfg),
        Some(&WebUrlParts::parse(&start_url)?.item_key),
    );

    let mut metadata = MetadataMap::new();
    metadata.insert(
        "web_map_scope_prefix".into(),
        serde_json::json!(result.scope_prefix),
    );
    metadata.insert(
        "map_source".to_string(),
        serde_json::json!(result.map_source),
    );
    metadata.insert(
        "map_outcome".to_string(),
        serde_json::json!(result.outcome.as_str()),
    );
    metadata.insert(
        "sitemap_urls".to_string(),
        serde_json::json!(result.sitemap_urls),
    );
    metadata.insert(
        "pages_seen".to_string(),
        serde_json::json!(result.summary.pages_seen),
    );
    metadata.insert(
        "thin_pages".to_string(),
        serde_json::json!(result.summary.thin_pages),
    );
    metadata.insert(
        "elapsed_ms".to_string(),
        serde_json::json!(result.summary.elapsed_ms as u64),
    );
    if let Some(warning) = result.warning {
        axon_core::logging::log_warn(&format!("web site discovery incomplete: {warning}"));
        metadata.insert("warning".to_string(), serde_json::json!(warning));
    }

    Ok(ManifestDiscovery { items, metadata })
}

#[cfg(test)]
#[path = "site_discovery_tests.rs"]
mod tests;
