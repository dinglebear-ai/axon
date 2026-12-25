mod strategy;

#[cfg(test)]
pub(crate) use strategy::discovery_is_sufficient;
pub use strategy::{discover_site_urls, discover_site_urls_with_metadata};

use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use url::Url;

use axon_api::source::{FetchRequest, MetadataMap, RedactedHeaders};
use axon_core::http::normalize_url;

use super::is_excluded_url_path;
use super::url_utils::{
    MapScope, canonicalize_url_for_dedupe, normalize_map_candidate_url, sanitize_url_for_reporting,
};
use crate::boundary::FetchProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapDiscoveryOutcome {
    Completed,
    #[default]
    Empty,
    Failed,
}

impl MapDiscoveryOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Empty => "empty",
            Self::Failed => "failed",
        }
    }
}

/// The unified result of a `map` operation.
#[derive(Debug, Default)]
pub struct MapResult {
    pub scope_prefix: Option<String>,
    pub summary: super::CrawlSummary,
    pub urls: Vec<String>,
    pub sitemap_urls: usize,
    pub map_source: String,
    pub outcome: MapDiscoveryOutcome,
    pub warning: Option<String>,
}

/// Check URL against exclusions, also applying them relative to the effective scope root.
pub(crate) fn is_excluded_map_url(url: &str, excludes: &[String], scope_prefix_len: usize) -> bool {
    if is_excluded_url_path(url, excludes) {
        return true;
    }
    if excludes.is_empty() {
        return false;
    }
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    let path_lc = parsed.path().to_ascii_lowercase();
    let path = path_lc.as_str();

    let check_from = if scope_prefix_len > 0 {
        scope_prefix_len
    } else {
        match path[1..].find('/') {
            Some(n) => 1 + n,
            None => return false,
        }
    };

    let rel = match path.get(check_from..) {
        Some(r) if !r.is_empty() => r,
        _ => return false,
    };
    is_excluded_url_path(&format!("https://x{rel}"), excludes)
}

pub fn merge_map_candidate_urls(
    existing: Vec<String>,
    candidates: Vec<String>,
    scope: &MapScope,
    drop_query: bool,
) -> Vec<String> {
    let mut merged = Vec::new();
    let mut seen = HashSet::new();

    for url in existing {
        let Some(canonical) = canonicalize_url_for_dedupe(&url) else {
            continue;
        };
        if seen.insert(canonical.clone()) {
            merged.push(canonical);
        }
    }

    for url in candidates {
        let Some(canonical) = normalize_map_candidate_url(&url, scope, drop_query) else {
            continue;
        };
        if seen.insert(canonical.clone()) {
            merged.push(canonical);
        }
    }

    merged
}

/// Merge sitemap and llms.txt candidates while preferring a direct Markdown
/// representation over the equivalent extensionless HTML page.
fn advertised_markdown_alternates(llms_urls: &[String]) -> HashSet<String> {
    llms_urls
        .iter()
        .filter_map(|raw| {
            let mut url = Url::parse(raw).ok()?;
            let path = url.path();
            let route = path
                .strip_suffix(".md")
                .or_else(|| path.strip_suffix(".markdown"))?
                .to_string();
            url.set_path(&route);
            canonicalize_url_for_dedupe(url.as_ref())
        })
        .collect()
}

fn is_advertised_markdown_alternate(url: &str, markdown_alternates: &HashSet<String>) -> bool {
    canonicalize_url_for_dedupe(url)
        .is_some_and(|canonical| markdown_alternates.contains(&canonical))
}

/// Merge sitemap and llms.txt candidates while preferring only Markdown
/// alternates that were explicitly advertised by llms.txt.
///
/// This provenance requirement is deliberate: merely discovering both
/// `/guide` and `/guide.md` somewhere on a site is not enough evidence
/// that they are interchangeable documents.
pub(crate) fn merge_discovery_candidate_urls(
    sitemap_urls: Vec<String>,
    llms_urls: Vec<String>,
) -> Vec<String> {
    let markdown_alternates = advertised_markdown_alternates(&llms_urls);

    sitemap_urls
        .into_iter()
        .filter(|url| !is_advertised_markdown_alternate(url, &markdown_alternates))
        .chain(llms_urls)
        .collect()
}

/// Merge bounded root anchors without reintroducing an HTML route that an
/// explicitly advertised llms.txt Markdown representation already replaced.
pub(crate) fn merge_discovery_and_anchor_urls(
    discovery_urls: Vec<String>,
    anchor_urls: Vec<String>,
    llms_urls: &[String],
    scope: &MapScope,
) -> Vec<String> {
    let markdown_alternates = advertised_markdown_alternates(llms_urls);
    let anchor_urls = anchor_urls
        .into_iter()
        .filter(|url| !is_advertised_markdown_alternate(url, &markdown_alternates))
        .collect();
    merge_map_candidate_urls(discovery_urls, anchor_urls, scope, true)
}

pub(crate) async fn resolve_map_seed_url_with_metadata(
    start_url: &str,
    fetch: Arc<dyn FetchProvider>,
    metadata: &MetadataMap,
) -> Result<String, Box<dyn Error>> {
    let normalized = normalize_url(start_url);
    let report_url = sanitize_url_for_reporting(start_url);
    let response = fetch
        .fetch(FetchRequest {
            uri: normalized.into_owned(),
            method: "GET".to_string(),
            headers: RedactedHeaders {
                headers: Vec::new(),
            },
            body: None,
            timeout_ms: None,
            max_bytes: Some(512 * 1024),
            credential_refs: Vec::new(),
            metadata: metadata.clone(),
        })
        .await
        .map_err(|error| format!("GET failed resolving map seed {report_url}: {error}"))?;
    if !(200..300).contains(&response.status) {
        return Err(format!(
            "non-success status resolving map seed {report_url}: {}",
            response.status
        )
        .into());
    }
    Ok(response.final_uri)
}

fn derive_map_scope_url(requested_url: &str, resolved_url: &str) -> Option<String> {
    let requested_canonical = canonicalize_url_for_dedupe(requested_url)?;
    let requested = Url::parse(&requested_canonical).ok()?;
    let resolved_is_directory = Url::parse(resolved_url)
        .ok()
        .is_some_and(|url| url.path() != "/" && url.path().ends_with('/'));
    let resolved_canonical = canonicalize_url_for_dedupe(resolved_url)
        .or_else(|| canonicalize_url_for_dedupe(requested_url))?;
    let mut resolved = Url::parse(&resolved_canonical).ok()?;

    // A root request means "the whole resolved site", even when the origin
    // redirects `/` to a deep landing page. For a non-root request, however,
    // a redirect may be the canonical subsection path; retain that resolved
    // path rather than transplanting a stale path onto the new origin.
    let requested_path = requested.path().trim_end_matches('/');
    let scope_path = if requested_path.is_empty() {
        String::new()
    } else {
        resolved.path().trim_end_matches('/').to_string()
    };

    resolved.set_path(if scope_path.is_empty() {
        "/"
    } else {
        &scope_path
    });
    let canonical = canonicalize_url_for_dedupe(resolved.as_ref())?;
    if resolved_is_directory && !requested_path.is_empty() {
        let mut directory = Url::parse(&canonical).ok()?;
        let path = format!("{}/", directory.path().trim_end_matches('/'));
        directory.set_path(&path);
        Some(directory.to_string())
    } else {
        Some(canonical)
    }
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;

pub fn derive_map_scope(requested_url: &str, resolved_url: &str) -> Option<MapScope> {
    let scope_url = derive_map_scope_url(requested_url, resolved_url)?;
    let parsed = Url::parse(&scope_url).ok()?;
    let path = parsed.path().trim_end_matches('/');

    let segment_count = path.split('/').filter(|s| !s.is_empty()).count();

    Some(MapScope {
        host: parsed.host_str()?.to_string(),
        path_prefix: if path.is_empty() || segment_count <= 1 {
            None
        } else {
            Some(path.to_string())
        },
    })
}

/// Build a `MapResult` for a discovery-sourced map (sitemap / sitemap+llms / llms).
fn build_discovery_map_result(
    scope: &MapScope,
    urls: Vec<String>,
    raw_sitemap_count: usize,
    map_source: &str,
    elapsed_ms: u128,
    warning: Option<String>,
) -> MapResult {
    let outcome = if urls.is_empty() && warning.is_some() {
        MapDiscoveryOutcome::Failed
    } else if urls.is_empty() {
        MapDiscoveryOutcome::Empty
    } else {
        MapDiscoveryOutcome::Completed
    };
    MapResult {
        scope_prefix: scope.path_prefix.clone(),
        summary: super::CrawlSummary {
            elapsed_ms,
            ..Default::default()
        },
        sitemap_urls: raw_sitemap_count,
        urls,
        map_source: map_source.to_string(),
        outcome,
        warning,
    }
}
