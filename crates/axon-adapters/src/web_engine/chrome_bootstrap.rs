//! Chrome runtime bootstrap: CDP probe, WebSocket URL pre-resolution, and
//! initial render mode resolution.
//!
//! Shared by both CLI sync-crawl and the services crawl_sync layer.

use axon_core::config::{Config, RenderMode};
use axon_core::http::{
    cdp_websocket_bearer_header, check_cdp_websocket_origin, resolve_cdp_ws_url,
};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ChromeBootstrapOutcome {
    pub remote_ready: bool,
    /// Pre-resolved CDP WebSocket URL (`ws://host:port/devtools/browser/UUID`).
    pub resolved_ws_url: Option<String>,
    /// The probe exhausted its retries — the remote endpoint is unreachable.
    /// Distinct from `remote_ready == false` alone, which also covers "no
    /// remote configured" and "advertised socket is on another host".
    pub remote_unreachable: bool,
    pub warnings: Vec<String>,
}

pub fn chrome_runtime_requested(cfg: &Config) -> bool {
    !cfg.cache_http_only && matches!(cfg.render_mode, RenderMode::Chrome | RenderMode::AutoSwitch)
}

pub async fn bootstrap_chrome_runtime(cfg: &Config) -> ChromeBootstrapOutcome {
    let mut outcome = ChromeBootstrapOutcome {
        remote_ready: false,
        resolved_ws_url: None,
        remote_unreachable: false,
        warnings: Vec::new(),
    };

    if !chrome_runtime_requested(cfg) {
        return outcome;
    }
    let Some(remote_url) = cfg.chrome_remote_url.as_deref() else {
        outcome.warnings.push(
            "AXON_CHROME_REMOTE_URL is unset; using Spider local Chrome launcher".to_string(),
        );
        return outcome;
    };

    // A pre-resolved ws:// URL needs no discovery (matches
    // resolve_cdp_ws_url's own shortcut).
    if remote_url.starts_with("ws://") || remote_url.starts_with("wss://") {
        outcome.remote_ready = true;
        outcome.resolved_ws_url = Some(remote_url.to_string());
        return outcome;
    }

    let bootstrap_timeout = Duration::from_millis(cfg.chrome_bootstrap_timeout_ms);
    let mut last_error = String::new();
    for attempt in 0..=cfg.chrome_bootstrap_retries {
        let probe = tokio::time::timeout(bootstrap_timeout, resolve_cdp_ws_url(remote_url));
        match probe.await {
            Ok(Ok(ws_url)) => {
                // Keep the configured URL on a rejected socket: replacing it
                // would make later origin checks compare the socket to itself.
                let bearer = std::env::var("AXON_CHROME_BEARER_TOKEN").ok();
                match accept_socket(remote_url, &ws_url, bearer.as_deref()) {
                    Ok(()) => {
                        outcome.remote_ready = true;
                        outcome.resolved_ws_url = Some(ws_url);
                    }
                    Err(error) => outcome.warnings.push(error),
                }
                return outcome;
            }
            Ok(Err(error)) => last_error = error,
            Err(_) => {
                last_error = format!(
                    "Chrome discovery at AXON_CHROME_REMOTE_URL timed out after {}ms",
                    cfg.chrome_bootstrap_timeout_ms
                );
            }
        }
        if attempt < cfg.chrome_bootstrap_retries {
            tokio::time::sleep(Duration::from_millis(200 * (attempt as u64 + 1))).await;
        }
    }

    outcome.remote_unreachable = true;
    outcome.warnings.push(format!(
        "remote chrome is unreachable after {} probe attempt(s); \
         falling back to local Chrome launcher: {last_error}",
        cfg.chrome_bootstrap_retries + 1
    ));

    outcome
}

/// Accept a discovered socket, holding it to the exact configured origin when a
/// bearer token would be sent to it.
fn accept_socket(remote_url: &str, ws_url: &str, bearer: Option<&str>) -> Result<(), String> {
    check_cdp_websocket_origin(remote_url, ws_url)?;
    match bearer.filter(|token| !token.is_empty()) {
        Some(token) if cdp_websocket_bearer_header(remote_url, ws_url, token).is_none() => {
            Err("authenticated Chrome discovery returned a different origin".to_string())
        }
        _ => Ok(()),
    }
}

/// Fold a bootstrap outcome back into the render `Config`.
///
/// On success the pre-resolved `ws://` URL replaces the discovery URL so the
/// per-render `/json/version` round-trip is skipped. On a confirmed-unreachable
/// remote the URL is **cleared** — leaving it set would make spider redial the
/// dead endpoint (~11 attempts) and then silently degrade to a browserless
/// HTTP crawl instead of launching a local Chrome (bead axon_rust-nkh6y).
/// A rejected socket, or no remote configured, leaves the config as-is.
pub fn apply_bootstrap_outcome(cfg: &mut Config, outcome: &ChromeBootstrapOutcome) {
    if let Some(ws_url) = &outcome.resolved_ws_url {
        cfg.chrome_remote_url = Some(ws_url.clone());
    } else if outcome.remote_unreachable {
        cfg.chrome_remote_url = None;
    }
}

pub fn resolve_initial_mode(cfg: &Config) -> RenderMode {
    if cfg.cache_http_only {
        return RenderMode::Http;
    }
    match cfg.render_mode {
        RenderMode::AutoSwitch => RenderMode::Http,
        m => m,
    }
}

#[cfg(test)]
#[path = "chrome_bootstrap_tests.rs"]
mod tests;
