//! Parsing helpers for the web adapter's `validated_options` (see
//! `crates/axon-route/src/web_options.rs` for the validation pass that runs
//! before these values ever reach the adapter) and the `Config` the in-crate
//! `web_engine` module (relocated from the former `axon-crawl` crate in Wave
//! 2a) needs for `Site`/`Docs` discovery.

use std::path::PathBuf;

use axon_api::source::*;
use axon_core::config::Config;
use serde_json::Value;

use crate::providers::chrome_render::map_render_mode;

/// Mirrors `axon_core::config::Config::default().min_markdown_chars`. Kept as
/// a local constant (rather than depending on `Config::default()` from the
/// hot per-item acquire path) because `acquire` only needs this one scalar,
/// not a full `Config`.
const DEFAULT_MIN_MARKDOWN_CHARS: usize = 200;

pub(super) fn effective_render_mode(values: &MetadataMap) -> RenderMode {
    if bool_option(values, "cache_http_only").unwrap_or(false)
        && cache_policy(values) != CachePolicy::Bypass
    {
        return RenderMode::Http;
    }
    values
        .get("render_mode")
        .and_then(|value| serde_json::from_value::<RenderMode>(value.clone()).ok())
        .unwrap_or(RenderMode::AutoSwitch)
}

pub(super) fn min_markdown_chars(values: &MetadataMap) -> usize {
    usize_option(values, "min_markdown_chars").unwrap_or(DEFAULT_MIN_MARKDOWN_CHARS)
}

/// `--warc <PATH>` / `validated_options.warc_path` (issue #298 Wave 2b
/// regression 2): the file the per-item acquire loop archives every
/// fetched/rendered page into. See `web::warc`.
pub(super) fn warc_path(values: &MetadataMap) -> Option<PathBuf> {
    values
        .get("warc_path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
}

/// `etag_conditional` (issue #298 Wave 2b regression 3): gates whether
/// `web::acquire` attaches a prior `If-None-Match` value (when one is present
/// on the incoming `ManifestItem.metadata["web_etag"]`) to its HTTP-mode
/// fetch requests. See `web::acquire::acquire_via_fetch`.
pub(super) fn etag_conditional(values: &MetadataMap) -> bool {
    bool_option(values, "etag_conditional").unwrap_or(false)
}

pub(super) fn verticals_enabled(values: &MetadataMap) -> bool {
    bool_option(values, "verticals_enabled").unwrap_or(true)
}

pub(super) fn auto_dispatch_skip(values: &MetadataMap) -> Vec<String> {
    string_array_option(values, "auto_dispatch_skip")
}

pub(super) fn user_agent(values: &MetadataMap) -> Option<String> {
    values
        .get("user_agent")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string)
}

pub(super) fn headers(values: &MetadataMap) -> Vec<RedactedHeader> {
    values
        .get("headers")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|entries| entries.iter())
        .filter_map(|(name, value)| {
            value.as_str().map(|value| RedactedHeader {
                name: name.clone(),
                value: value.to_string(),
                redacted: false,
            })
        })
        .collect()
}

pub(super) fn cache_policy(values: &MetadataMap) -> CachePolicy {
    values
        .get("cache_policy")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_else(|| {
            if etag_conditional(values) {
                CachePolicy::Revalidate
            } else {
                CachePolicy::Bypass
            }
        })
}

pub(super) fn respect_robots(values: &MetadataMap) -> bool {
    bool_option(values, "respect_robots").unwrap_or(false)
}

/// `delay_ms`: the shortest pause between two requests to one host.
pub(super) fn delay(values: &MetadataMap) -> std::time::Duration {
    std::time::Duration::from_millis(
        values
            .get("delay_ms")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
    )
}

/// `exclude_hosts`: hosts, with their subdomains, that must never be contacted.
/// Providers read the same key from their request metadata.
pub(crate) fn exclude_hosts(values: &MetadataMap) -> Vec<String> {
    string_array_option(values, "exclude_hosts")
}

fn vertical_cache_ttl_secs(values: &MetadataMap) -> Option<std::collections::HashMap<String, u64>> {
    values
        .get("vertical_cache_ttl_secs")
        .and_then(Value::as_object)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|(name, value)| value.as_u64().map(|ttl| (name.clone(), ttl)))
                .collect()
        })
}

/// `--automation-script <PATH>` / `validated_options.automation_script`
/// (issue #298 Wave 2b regression 1): wraps the validated non-empty file-path
/// string (see `axon-route::web_options::validate_option`) into an
/// [`ArtifactRef`] so it can travel through the transport-neutral
/// `RenderRequest` DTO. There is no dedicated `ArtifactKind` variant for "a
/// locally-referenced script file" (see `ArtifactKind`'s variants in
/// `axon-api::source::common`); `RawContent` is the closest fit and is not
/// itself interpreted by the render provider, which resolves the script
/// purely from `uri` as a filesystem path — see
/// `providers::chrome_render::ChromeRenderProvider::build_config`.
pub(super) fn automation_script_ref(values: &MetadataMap) -> Option<ArtifactRef> {
    let path = values.get("automation_script")?.as_str()?.to_string();
    Some(ArtifactRef {
        artifact_id: ArtifactId::new(format!("automation_script:{path}")),
        artifact_kind: ArtifactKind::RawContent,
        uri: path,
        size_bytes: None,
        content_hash: None,
        created_at: super::timestamp(),
    })
}

pub(super) fn render_metadata(values: &MetadataMap) -> MetadataMap {
    const KEYS: &[&str] = &[
        "normalize",
        "block_assets",
        "chrome_wait_for_selector",
        "root_selector",
        "exclude_selector",
        "chrome_screenshot",
        "format",
        "output_dir",
        "user_agent",
    ];
    MetadataMap(
        KEYS.iter()
            .filter_map(|key| {
                values
                    .get(*key)
                    .cloned()
                    .map(|value| ((*key).to_string(), value))
            })
            .collect(),
    )
}

fn bool_option(values: &MetadataMap, key: &str) -> Option<bool> {
    values.get(key).and_then(Value::as_bool)
}

fn u32_option(values: &MetadataMap, key: &str) -> Option<u32> {
    values
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

fn usize_option(values: &MetadataMap, key: &str) -> Option<usize> {
    values.get(key).and_then(Value::as_u64).map(|v| v as usize)
}

fn string_array_option(values: &MetadataMap, key: &str) -> Vec<String> {
    values
        .get(key)
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| entry.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Build the `web_engine` `Config` for in-memory web URL discovery,
/// driven by `plan.route.validated_options` (falling back to `Config::default()`
/// for anything absent). The map lane does not use crawl output as a handoff,
/// so its output directory is intentionally empty.
///
/// `url_blacklist` maps onto `Config::exclude_path_prefix` — the closest
/// existing engine knob (`runtime::configure_website_with_crawl_id` folds it,
/// together with the SSRF blacklist, into Spider's `with_blacklist_url`).
pub(super) fn build_discovery_config(plan: &SourcePlan) -> Config {
    let values = &plan.route.validated_options.values;
    let mut cfg = Config {
        output_dir: Default::default(),
        embed: false,
        // The ledger remains the publication/staleness authority, while this
        // flag controls Spider's HTTP response cache during acquisition.
        cache: cache_policy(values) != CachePolicy::Bypass,
        render_mode: map_render_mode(effective_render_mode(values)),
        ..Config::default()
    };
    if let Some(value) = u32_option(values, "max_pages") {
        cfg.max_pages = value;
    }
    if let Some(value) = usize_option(values, "max_depth") {
        cfg.max_depth = value;
    }
    if let Some(value) = bool_option(values, "include_subdomains") {
        cfg.include_subdomains = value;
    }
    if let Some(value) = bool_option(values, "respect_robots") {
        cfg.respect_robots = value;
    }
    if let Some(value) = bool_option(values, "discover_sitemaps") {
        cfg.discover_sitemaps = value;
    }
    if let Some(value) = bool_option(values, "discover_llms_txt") {
        cfg.discover_llms_txt = value;
    }
    if let Some(value) = usize_option(values, "max_llms_txt_urls") {
        cfg.max_llms_txt_urls = value;
    }
    if let Some(value) = usize_option(values, "max_sitemaps") {
        cfg.max_sitemaps = value;
    }
    if let Some(value) = u32_option(values, "sitemap_since_days") {
        cfg.sitemap_since_days = value;
    }
    if let Some(value) = usize_option(values, "min_markdown_chars") {
        cfg.min_markdown_chars = value;
    }
    if let Some(value) = bool_option(values, "drop_thin_markdown") {
        cfg.drop_thin_markdown = value;
    }
    if let Some(value) = bool_option(values, "etag_conditional") {
        cfg.etag_conditional = value;
    }
    if values.contains_key("cache_policy") {
        cfg.etag_conditional = cache_policy(values) == CachePolicy::Revalidate;
    }
    cfg.cache_http_only = bool_option(values, "cache_http_only").unwrap_or(false);
    cfg.normalize = bool_option(values, "normalize").unwrap_or(false);
    cfg.block_assets = bool_option(values, "block_assets").unwrap_or(false);
    cfg.chrome_screenshot = bool_option(values, "chrome_screenshot").unwrap_or(false);
    cfg.sitemap_only = bool_option(values, "sitemap_only").unwrap_or(false);
    cfg.chrome_wait_for_selector = values
        .get("chrome_wait_for_selector")
        .and_then(Value::as_str)
        .map(str::to_string);
    cfg.root_selector = values
        .get("root_selector")
        .and_then(Value::as_str)
        .map(str::to_string);
    cfg.exclude_selector = values
        .get("exclude_selector")
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(value) = values.get("format")
        && let Ok(format) = serde_json::from_value(value.clone())
    {
        cfg.format = format;
    }
    cfg.path_budgets = values
        .get("path_budgets")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|entries| entries.iter())
        .filter_map(|(path, limit)| {
            limit
                .as_u64()
                .and_then(|limit| u32::try_from(limit).ok())
                .map(|limit| (path.clone(), limit))
        })
        .collect();
    if let Some(output_dir) = values.get("output_dir").and_then(Value::as_str) {
        cfg.output_dir = output_dir.into();
    }
    cfg.enable_verticals = verticals_enabled(values);
    if let Some(value) = vertical_cache_ttl_secs(values) {
        cfg.vertical_cache_ttl_secs = value;
    }
    cfg.auto_dispatch_skip = auto_dispatch_skip(values);
    cfg.user_agent = user_agent(values);
    cfg.custom_headers = headers(values)
        .into_iter()
        .map(|header| format!("{}: {}", header.name, header.value))
        .collect();
    let whitelist = string_array_option(values, "url_whitelist");
    if !whitelist.is_empty() {
        cfg.url_whitelist = whitelist;
    }
    let blacklist = string_array_option(values, "url_blacklist");
    if !blacklist.is_empty() {
        cfg.exclude_path_prefix.extend(blacklist);
    }
    cfg
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;
