use axon_api::source::{AuthMode, AuthSnapshot, CallerContext, TransportKind, Visibility};
use axon_authz::{VisibilityPolicy, has_explicit_scope};
use axon_core::config::{Config, ConfigOverrides};
use axon_core::http::{normalize_url, validate_url};
use axon_services as services;
use axon_services::client_contract::{
    RestBrandRequest as BrandRequest, RestDiffRequest as DiffRequest, RestMapRequest as MapRequest,
    RestResearchRequest as ResearchRequest, RestScreenshotRequest as ScreenshotRequest,
    RestSearchRequest as SearchRequest, RestSummarizeRequest as SummarizeRequest,
};
use axon_services::transport;
use axon_services::types::SearchOptions;
use axum::{Extension, extract::State, http::StatusCode};
use lab_auth::AuthContext;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

use super::super::error::HttpError;
use super::super::json::Json;
use super::rag::required_text;

/// Conditional scope upgrade (`mutates_if`, axon #298 follow-up).
///
/// `/v1/search` and `/v1/research` are routed under `read_routes` (declared
/// `axon:read`, matching `docs/pipeline-unification/surfaces/tool-contract.md`'s
/// Auth and Visibility table and axon-mcp's `required_scope_for`), but
/// neither has a non-mutating default form today: [`search`] always calls
/// `services::search_crawl::search_and_index_sources`, and [`research`] /
/// `research_stream` always call `services::search::research_with_context` —
/// both unconditionally enqueue one bounded Source job per result URL, with no
/// request-level opt-out on `SearchRequest`/`ResearchRequest`. Enforced
/// in-handler (mirroring `memory_routes::import_memories`'s `replace_scope`
/// elevation) so the router group's declared `axon:read` class stays intact
/// for docs/schema purposes while actual authorization matches real
/// (mutating) behavior. `LoopbackDev` has no `AuthContext` and is locally
/// trusted, matching every other elevation check in this crate.
///
/// Uses [`has_explicit_scope`], not `scope_satisfies` (CWE-863 fix). The
/// broad `scope_satisfies` helper deliberately treats `axon:read` and
/// `axon:write` as interchangeable for ordinary read/write routes — a
/// documented OAuth dual-scope compatibility affordance (see
/// `docs/pipeline-unification/runtime/security-contract.md`'s "Contract"
/// paragraph and `docs/pipeline-unification/runtime/auth-contract.md`'s
/// "Scope Rules"). If this elevation check used `scope_satisfies`, a
/// read-only caller (`axon:read` only) would already satisfy the
/// `axon:write` requirement, making the whole elevation a silent no-op —
/// exactly the hole this function exists to close. `has_explicit_scope`
/// requires the caller to hold `axon:write` literally.
///
/// Mirrors `axon_mcp::server::server_authz::mutates_if_upgrade` /
/// `check_scope_explicit` — see that function's doc comment for why
/// `ask`/`evaluate`/`suggest`/`summarize` stay ungated (they do not enqueue
/// jobs in the current runtime).
pub(super) fn require_mutates_if_write_scope(
    auth: Option<&Extension<AuthContext>>,
) -> Result<(), HttpError> {
    match auth {
        None => Ok(()),
        Some(Extension(auth_ctx)) if has_explicit_scope(&auth_ctx.scopes, "axon:write") => Ok(()),
        Some(_) => Err(HttpError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "requires scope: axon:write (this call enqueues a background job)",
        )),
    }
}

pub(super) fn auth_snapshot_from_context(auth: &AuthContext) -> AuthSnapshot {
    let auth_mode = if auth.sub == "static-bearer" {
        AuthMode::StaticToken
    } else {
        AuthMode::Oauth
    };
    let mut caller = CallerContext {
        caller_id: Some(auth.sub.clone()),
        transport: TransportKind::Rest,
        trusted_local: false,
        scopes: auth.scopes.clone(),
        visibility_ceiling: Visibility::Public,
        auth_mode,
        token_id: None,
        display_name: None,
    };
    caller.visibility_ceiling = VisibilityPolicy::new().ceiling_for(&caller);
    AuthSnapshot::from_caller(&caller, caller.visibility_ceiling, "runtime")
}

#[path = "exploration_stream.rs"]
pub(crate) mod exploration_stream;
pub(crate) use exploration_stream::{research_stream, summarize_stream};

#[cfg(test)]
#[path = "exploration_tests.rs"]
mod tests;

pub(super) type WebState = (super::super::state::AppState, Arc<Config>);

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub(crate) struct EndpointsRequest {
    url: String,
    include_bundles: Option<bool>,
    first_party_only: Option<bool>,
    unique_only: Option<bool>,
    max_scripts: Option<usize>,
    max_scan_bytes: Option<usize>,
    verify: Option<bool>,
    capture_network: Option<bool>,
    probe_rpc: Option<bool>,
    probe_rpc_subdomains: Option<bool>,
}

#[utoipa::path(
    post,
    path = "/v1/summarize",
    request_body = SummarizeRequest,
    responses(
        (status = 200, description = "Brief LLM summary of scraped URL content", body = serde_json::Value),
        (status = 400, description = "Invalid summarize request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream crawl, render, or LLM service unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn summarize(
    State((_state, cfg)): State<WebState>,
    Json(req): Json<SummarizeRequest>,
) -> Result<Json<services::types::SummarizeResult>, HttpError> {
    let urls = summarize_request_urls(&req)?;
    let cfg = summarize_config(&cfg, &req)?;
    services::summarize::summarize(&cfg, &urls, None)
        .await
        .map(Json)
        .map_err(HttpError::from_box)
}

#[utoipa::path(
    post,
    path = "/v1/map",
    request_body = MapRequest,
    responses(
        (status = 200, description = "Discovered URLs", body = serde_json::Value),
        (status = 400, description = "Invalid map request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream source service unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn map(
    State((state, _cfg)): State<WebState>,
    Json(req): Json<MapRequest>,
) -> Result<Json<services::types::MapResult>, HttpError> {
    let url = required_text(&req.url, "url")?;
    let url = normalize_url(url);
    services::map::discover_with_context(
        state.service_context.as_ref(),
        &url,
        map_options(req.limit, req.offset),
        None,
    )
    .await
    .map(Json)
    .map_err(HttpError::from_box)
}

#[utoipa::path(
    post,
    path = "/v1/endpoints",
    request_body = EndpointsRequest,
    responses(
        (status = 200, description = "Discovered endpoint report", body = services::types::EndpointReport),
        (status = 400, description = "Invalid endpoint discovery request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream fetch or verification service unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn endpoints(
    State((_state, cfg)): State<WebState>,
    Json(req): Json<EndpointsRequest>,
) -> Result<Json<services::types::EndpointReport>, HttpError> {
    let url = required_text(&req.url, "url")?;
    validate_url(url)
        .map_err(|err| HttpError::new(StatusCode::BAD_REQUEST, "bad_request", err.to_string()))?;
    let mut options = services::endpoints::options_from_config(&cfg);
    if let Some(value) = req.include_bundles {
        options.include_bundles = value;
    }
    if let Some(value) = req.first_party_only {
        options.first_party_only = value;
    }
    if let Some(value) = req.unique_only {
        options.unique_only = value;
    }
    if let Some(value) = req.max_scripts {
        options.max_scripts = value;
    }
    if let Some(value) = req.max_scan_bytes {
        options.max_scan_bytes = value;
    }
    if let Some(value) = req.verify {
        options.verify = value;
    }
    if let Some(value) = req.capture_network {
        options.capture_network = value;
    }
    if let Some(value) = req.probe_rpc {
        options.probe_rpc = value;
    }
    if let Some(value) = req.probe_rpc_subdomains {
        options.probe_rpc_subdomains = value;
    }
    services::endpoints::discover(&cfg, url, options, None)
        .await
        .map(Json)
        .map_err(HttpError::from_box_send_sync)
}

#[utoipa::path(
    post,
    path = "/v1/brand",
    request_body = BrandRequest,
    responses(
        (status = 200, description = "Extracted brand identity from a URL", body = services::types::BrandResult),
        (status = 400, description = "Invalid brand request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream page fetch unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn brand(
    State((_state, cfg)): State<WebState>,
    Json(req): Json<BrandRequest>,
) -> Result<Json<services::types::BrandResult>, HttpError> {
    let url = required_text(&req.url, "url")?;
    validate_url(url)
        .map_err(|err| HttpError::new(StatusCode::BAD_REQUEST, "bad_request", err.to_string()))?;
    services::brand::brand(&cfg, url, None)
        .await
        .map(Json)
        .map_err(HttpError::from_box)
}

#[utoipa::path(
    post,
    path = "/v1/diff",
    request_body = DiffRequest,
    responses(
        (status = 200, description = "Markdown, metadata, and link diff between two URLs", body = services::types::DiffResult),
        (status = 400, description = "Invalid diff request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream scrape unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn diff(
    State((_state, cfg)): State<WebState>,
    Json(req): Json<DiffRequest>,
) -> Result<Json<services::types::DiffResult>, HttpError> {
    let url_a = required_text(&req.url_a, "url_a")?;
    let url_b = required_text(&req.url_b, "url_b")?;
    validate_url(url_a)
        .map_err(|err| HttpError::new(StatusCode::BAD_REQUEST, "bad_request", err.to_string()))?;
    validate_url(url_b)
        .map_err(|err| HttpError::new(StatusCode::BAD_REQUEST, "bad_request", err.to_string()))?;
    let cfg = cfg.apply_overrides(&ConfigOverrides {
        render_mode: req.render_mode,
        ..ConfigOverrides::default()
    });
    services::diff::diff(&cfg, url_a, url_b, None)
        .await
        .map(Json)
        .map_err(HttpError::from_box)
}

#[utoipa::path(
    post,
    path = "/v1/screenshot",
    request_body = ScreenshotRequest,
    responses(
        (status = 200, description = "Captured screenshot artifact metadata", body = services::types::ScreenshotResult),
        (status = 400, description = "Invalid screenshot request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Chrome screenshot service unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn screenshot(
    State((_state, cfg)): State<WebState>,
    Json(req): Json<ScreenshotRequest>,
) -> Result<Json<services::types::ScreenshotResult>, HttpError> {
    let url = required_text(&req.url, "url")?;
    validate_url(url)
        .map_err(|err| HttpError::new(StatusCode::BAD_REQUEST, "bad_request", err.to_string()))?;
    let (viewport_width, viewport_height) = parse_viewport(
        req.viewport.as_deref(),
        cfg.viewport_width,
        cfg.viewport_height,
    )?;
    let cfg = cfg.apply_overrides(&ConfigOverrides {
        viewport_width: Some(viewport_width),
        viewport_height: Some(viewport_height),
        screenshot_full_page: req.full_page,
        ..ConfigOverrides::default()
    });
    services::screenshot::screenshot_capture(&cfg, url)
        .await
        .map(Json)
        .map_err(HttpError::from_box)
}

#[utoipa::path(
    post,
    path = "/v1/search",
    request_body = SearchRequest,
    responses(
        (status = 200, description = "Search results and queued source auto-index jobs", body = serde_json::Value),
        (status = 400, description = "Invalid search request", body = crate::server::error::ErrorBody),
        (status = 502, description = "Upstream search service unavailable", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn search(
    State((state, cfg)): State<WebState>,
    auth: Option<Extension<AuthContext>>,
    Json(req): Json<SearchRequest>,
) -> Result<Json<serde_json::Value>, HttpError> {
    require_mutates_if_write_scope(auth.as_ref())?;
    let query = required_text(&req.query, "query")?;
    let caller_auth_snapshot = auth
        .as_ref()
        .map(|Extension(auth)| auth_snapshot_from_context(auth));
    let result = services::search_crawl::search_and_index_sources(
        &cfg,
        &state.service_context,
        query,
        search_options(&cfg, req.limit, req.offset, req.time_range.as_deref())?,
        false,
        caller_auth_snapshot,
    )
    .await
    .map_err(HttpError::from_box_send_sync)?;
    Ok(Json(json!({
        "results": result.results,
        "source_jobs": result.source_jobs,
        "source_jobs_rejected": result.source_jobs_rejected,
        "source_index_status": result.source_index_status,
    })))
}

#[utoipa::path(
    post,
    path = "/v1/research",
    request_body = ResearchRequest,
    responses(
        (status = 200, description = "Research synthesis", body = serde_json::Value),
        (status = 400, description = "Invalid research request", body = crate::server::error::ErrorBody),
        (status = 504, description = "Research request timed out", body = crate::server::error::ErrorBody)
    ),
    tag = "exploration"
)]
pub(crate) async fn research(
    State((state, cfg)): State<WebState>,
    auth: Option<Extension<AuthContext>>,
    Json(req): Json<ResearchRequest>,
) -> Result<Json<services::types::ResearchResult>, HttpError> {
    require_mutates_if_write_scope(auth.as_ref())?;
    let query = required_text(&req.query, "query")?.to_string();
    let opts = search_options(&cfg, req.limit, req.offset, req.time_range.as_deref())?;
    let service_context = Arc::clone(&state.service_context);
    let caller_auth_snapshot = auth
        .as_ref()
        .map(|Extension(auth)| auth_snapshot_from_context(auth));
    tokio::time::timeout(
        Duration::from_secs(35),
        services::search::research_with_context_tracked_with_auth(
            &cfg,
            &service_context,
            &query,
            opts,
            None,
            caller_auth_snapshot,
        ),
    )
    .await
    .map_err(|_| HttpError::new(StatusCode::GATEWAY_TIMEOUT, "timeout", "research timed out"))?
    .map(Json)
    .map_err(HttpError::from_box_send_sync)
}

pub(super) fn summarize_request_urls(req: &SummarizeRequest) -> Result<Vec<String>, HttpError> {
    let urls: Vec<String> = req
        .urls
        .clone()
        .unwrap_or_default()
        .into_iter()
        .chain(req.url.clone())
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
        .collect();
    if urls.is_empty() {
        return Err(HttpError::bad_request("url or urls is required"));
    }
    Ok(urls)
}

pub(super) fn summarize_config(cfg: &Config, req: &SummarizeRequest) -> Result<Config, HttpError> {
    validate_forwarded_headers(&req.headers)?;
    Ok(cfg.apply_overrides(&ConfigOverrides {
        render_mode: req.render_mode,
        root_selector: req.root_selector.clone(),
        exclude_selector: req.exclude_selector.clone(),
        custom_headers: if req.headers.is_empty() {
            None
        } else {
            Some(req.headers.clone())
        },
        ..ConfigOverrides::default()
    }))
}

fn validate_forwarded_headers(headers: &[String]) -> Result<(), HttpError> {
    axon_core::http::validate_custom_header_policy(headers).map_err(HttpError::bad_request)
}

fn map_options(limit: Option<usize>, offset: Option<usize>) -> axon_services::types::MapOptions {
    transport::map_options(limit, offset)
}

pub(super) fn search_options(
    cfg: &Config,
    limit: Option<usize>,
    offset: Option<usize>,
    time_range: Option<&str>,
) -> Result<SearchOptions, HttpError> {
    let time_range = time_range
        .map(transport::parse_service_time_range)
        .transpose()
        .map_err(HttpError::bad_request)?;
    Ok(transport::search_options(
        limit,
        offset,
        time_range,
        cfg.search_limit,
    ))
}

fn parse_viewport(
    viewport: Option<&str>,
    fallback_w: u32,
    fallback_h: u32,
) -> Result<(u32, u32), HttpError> {
    let Some(value) = viewport.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok((fallback_w, fallback_h));
    };
    let Some((w, h)) = value.split_once('x') else {
        return Err(HttpError::bad_request(
            "viewport must use WxH format, for example 1280x720",
        ));
    };
    let w = w
        .parse::<u32>()
        .map_err(|_| HttpError::bad_request("viewport width must be a positive integer"))?;
    let h = h
        .parse::<u32>()
        .map_err(|_| HttpError::bad_request("viewport height must be a positive integer"))?;
    if w == 0 || h == 0 || w > 7680 || h > 4320 {
        return Err(HttpError::bad_request(
            "viewport must be between 1x1 and 7680x4320",
        ));
    }
    Ok((w, h))
}
