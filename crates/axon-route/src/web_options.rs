//! Parsing + validation for the web adapter's real (non-legacy) option set.
//!
//! Mirrors the "Web Adapter" required-options table in
//! `docs/pipeline-unification/sources/adapter-scopes.md` (lines 188-210):
//! `max_pages`, `max_depth`, `include_subdomains`, `respect_robots`, `delay_ms`,
//! `render_mode`, `headers`,
//! `discover_sitemaps`, `discover_llms_txt`, `max_llms_txt_urls`,
//! `max_sitemaps`, `sitemap_since_days`,
//! `url_whitelist`, `url_blacklist`, `etag_conditional`, `cache_policy`,
//! `min_markdown_chars`, `drop_thin_markdown`, `warc_path`,
//! `automation_script`, `verticals_enabled`, `vertical_cache_ttl_secs`,
//! `auto_dispatch_skip`, `user_agent`.
//!
//! This is a **parsing/validation** pass only (#298 Wave 0 prerequisite): it
//! rejects malformed option values before a `RoutePlan` is constructed, so a
//! validated value can flow into `RoutePlan.validated_options` /
//! `SourcePlan.route.validated_options`. It does not resolve the doc's
//! `default: config` entries (that lives in `axon-core::Config`, which
//! `axon-route` deliberately does not depend on — see the crate's
//! `Cargo.toml`), and it is not yet consumed by `WebSourceAdapter` — wiring
//! real acquisition off these options is a later wave.
//!
//! The web `AdapterDefinition` in `capability.rs` also allows the legacy
//! `manifest_path`/`markdown_root`/`map_urls` keys used by the current
//! disk-handoff bridge (`axon-services::web_source::run::resolve_web_run`).
//! Those are intentionally left unvalidated by this module — they are being
//! replaced, not hardened, by this pass; [`validate`] passes them through
//! untouched via its catch-all arm.

use axon_api::{CachePolicy, MetadataMap, RenderMode};
use axon_error::{ApiError, ErrorStage};
use serde_json::Value;

/// Validate every web-adapter option value present in `values`.
///
/// Keys not recognized as one of the real web options (including the legacy
/// `manifest_path`/`markdown_root`/`map_urls` trio) are left untouched here;
/// the router's generic `allowed_option_keys` membership check is what
/// rejects truly unknown keys before this ever runs.
pub(crate) fn validate(values: &MetadataMap) -> Result<(), ApiError> {
    for (key, value) in values.iter() {
        validate_option(key, value)?;
    }
    Ok(())
}

fn validate_option(key: &str, value: &Value) -> Result<(), ApiError> {
    match key {
        "max_pages" | "max_depth" | "max_sitemaps" | "max_llms_txt_urls" | "sitemap_since_days"
        | "min_markdown_chars" | "delay_ms" => expect_non_negative_integer(key, value),
        "include_subdomains" | "respect_robots" | "discover_sitemaps" | "discover_llms_txt"
        | "etag_conditional" | "drop_thin_markdown" | "verticals_enabled" | "cache_http_only"
        | "normalize" | "block_assets" | "chrome_screenshot" | "sitemap_only" => {
            expect_bool(key, value)
        }
        "render_mode" => expect_render_mode(value),
        "headers" => expect_headers(value),
        "cache_policy" => expect_cache_policy(value),
        "vertical_cache_ttl_secs" => expect_non_negative_integer_map(key, value),
        "path_budgets" => expect_non_negative_integer_map(key, value),
        "url_whitelist" | "url_blacklist" | "auto_dispatch_skip" => expect_string_array(key, value),
        "exclude_hosts" => expect_host_names(key, value),
        "warc_path"
        | "automation_script"
        | "user_agent"
        | "chrome_wait_for_selector"
        | "root_selector"
        | "exclude_selector"
        | "output_dir" => expect_nonempty_string(key, value),
        "format" => expect_scrape_format(value),
        // Legacy disk-handoff keys (`manifest_path`, `markdown_root`,
        // `map_urls`) and anything else the router already allowed: nothing
        // further to validate here.
        _ => Ok(()),
    }
}

fn expect_scrape_format(value: &Value) -> Result<(), ApiError> {
    match value.as_str() {
        Some("markdown" | "html" | "rawHtml" | "json" | "llm") => Ok(()),
        _ => Err(invalid_option(
            "format",
            "expected \"markdown\", \"html\", \"rawHtml\", \"json\", or \"llm\"",
        )),
    }
}

fn expect_headers(value: &Value) -> Result<(), ApiError> {
    let Some(headers) = value.as_object() else {
        return Err(invalid_option(
            "headers",
            "expected an object of string values",
        ));
    };
    for (name, value) in headers {
        if name.trim().is_empty() {
            return Err(invalid_option("headers", "header names must not be empty"));
        }
        match value.as_str() {
            Some(text) if !text.trim().is_empty() => {}
            _ => {
                return Err(invalid_option(
                    "headers",
                    &format!("header `{name}` must have a non-empty string value"),
                ));
            }
        }
    }
    Ok(())
}

fn expect_cache_policy(value: &Value) -> Result<(), ApiError> {
    serde_json::from_value::<CachePolicy>(value.clone())
        .map(|_| ())
        .map_err(|_| {
            invalid_option(
                "cache_policy",
                "expected \"bypass\", \"use\", \"revalidate\", or \"offline\"",
            )
        })
}

fn expect_non_negative_integer_map(key: &str, value: &Value) -> Result<(), ApiError> {
    let Some(entries) = value.as_object() else {
        return Err(invalid_option(
            key,
            "expected an object of non-negative integers",
        ));
    };
    for (name, ttl) in entries {
        if name.trim().is_empty() || ttl.as_u64().is_none() {
            return Err(invalid_option(
                key,
                &format!("entry `{name}` must be a non-negative integer"),
            ));
        }
    }
    Ok(())
}

fn expect_bool(key: &str, value: &Value) -> Result<(), ApiError> {
    if value.is_boolean() {
        Ok(())
    } else {
        Err(invalid_option(key, "expected a boolean"))
    }
}

/// `max_pages`/`max_depth`/`max_sitemaps`/`max_llms_txt_urls`/
/// `sitemap_since_days`/`min_markdown_chars`/`delay_ms` are all documented as
/// plain (non-negative) integers
/// with no fixed upper bound of their own — the doc calls them "hard caps",
/// not range-limited fields — so this only rejects negative numbers,
/// non-integers, and non-numbers.
fn expect_non_negative_integer(key: &str, value: &Value) -> Result<(), ApiError> {
    if value.as_u64().is_some() {
        Ok(())
    } else {
        Err(invalid_option(key, "expected a non-negative integer"))
    }
}

/// Delegates to `axon_api::RenderMode`'s own `Deserialize` impl so the set of
/// valid enum values (`http`, `chrome`, `auto_switch`) has exactly one source
/// of truth.
fn expect_render_mode(value: &Value) -> Result<(), ApiError> {
    serde_json::from_value::<RenderMode>(value.clone())
        .map(|_| ())
        .map_err(|_| {
            invalid_option(
                "render_mode",
                "expected \"http\", \"chrome\", or \"auto_switch\"",
            )
        })
}

fn expect_string_array(key: &str, value: &Value) -> Result<(), ApiError> {
    let Some(array) = value.as_array() else {
        return Err(invalid_option(key, "expected an array of strings"));
    };
    for (index, entry) in array.iter().enumerate() {
        match entry.as_str() {
            Some(text) if !text.trim().is_empty() => {}
            Some(_) => {
                return Err(invalid_option(
                    key,
                    &format!("entry {index} must not be empty"),
                ));
            }
            None => {
                return Err(invalid_option(
                    key,
                    &format!("entry {index} must be a string"),
                ));
            }
        }
    }
    Ok(())
}

/// Bare host names only: a scheme, port, path or wildcard would never match, and
/// the caller would believe the host is excluded.
fn expect_host_names(key: &str, value: &Value) -> Result<(), ApiError> {
    expect_string_array(key, value)?;
    let is_host = |name: &str| {
        name.strip_suffix('.')
            .unwrap_or(name)
            .split('.')
            .all(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            })
    };
    let names = value.as_array().into_iter().flatten();
    match names.filter_map(Value::as_str).find(|name| !is_host(name)) {
        Some(name) => Err(invalid_option(
            key,
            &format!("`{name}` must be a host name such as example.com"),
        )),
        None => Ok(()),
    }
}

fn expect_nonempty_string(key: &str, value: &Value) -> Result<(), ApiError> {
    match value.as_str() {
        Some(text) if !text.trim().is_empty() => Ok(()),
        Some(_) => Err(invalid_option(key, "must not be empty")),
        None => Err(invalid_option(key, "expected a non-empty string")),
    }
}

fn invalid_option(key: &str, reason: &str) -> ApiError {
    ApiError::new(
        "route.options.invalid",
        ErrorStage::Routing,
        format!("invalid value for web adapter option `{key}`: {reason}"),
    )
    .with_context("adapter", "web")
    .with_context("option", key.to_string())
    .with_context("reason", reason.to_string())
}

#[cfg(test)]
#[path = "web_options_tests.rs"]
mod tests;
