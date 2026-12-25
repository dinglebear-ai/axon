//! Shared Spider Chrome configuration for crawl, scrape, map rendering, and refetch.

use axon_core::config::{Config, RenderMode};
use axon_core::http::{
    cdp_spider_connection_url, connect_cdp_websocket, resolve_cdp_ws_url,
    ssrf_blacklist_compact_strings,
};
use axon_core::logging::log_warn;
use spider::features::chrome_common::{
    RequestInterceptConfiguration, ScreenShotConfig, ScreenshotParams, WaitForSelector,
};
use spider::website::Website;
use std::error::Error;
use std::time::Duration;

/// Longest wait for a page to stop changing after its network goes quiet.
const CONTENT_WAIT_SECS: u64 = 5;

/// Time for one page: the network wait, the content wait and 30 s to load.
pub(crate) fn default_browser_timeout_ms(cfg: &Config) -> u64 {
    cfg.chrome_network_idle_timeout_secs
        .saturating_add(CONTENT_WAIT_SECS + 30)
        .saturating_mul(1_000)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrowserTimeoutPolicy {
    FloorForBrowserWork,
    Exact,
}

pub(crate) fn chrome_intercept_config(cfg: &Config) -> RequestInterceptConfiguration {
    let mut intercept = RequestInterceptConfiguration::new(true);
    intercept.set_blacklist_patterns(Some(
        ssrf_blacklist_compact_strings()
            .iter()
            .map(ToString::to_string)
            // Chrome compares these as plain text with the whole address, for
            // the page, its redirects and what the page itself loads. It does
            // not check WebSockets, or frames and workers that run in a
            // separate process.
            .chain(cfg.exclude_hosts.iter().flat_map(|host| {
                let host = host.trim_end_matches('.').to_ascii_lowercase();
                ["://", "."].into_iter().flat_map(move |before| {
                    ["/", ":", "./", ".:"].map(|after| format!("{before}{host}{after}"))
                })
            }))
            .collect(),
    ));
    if cfg.chrome_remote_local_policy {
        intercept.set_remote_local_policy(true);
    }
    intercept
}

pub(crate) fn apply_spider_browser_defaults_with_timeout(
    cfg: &Config,
    website: &mut Website,
    mode: RenderMode,
    timeout_policy: BrowserTimeoutPolicy,
) {
    if !matches!(mode, RenderMode::Chrome) {
        return;
    }
    website
        .with_chrome_intercept(chrome_intercept_config(cfg))
        .with_stealth(true)
        // Chrome refuses every script and stylesheet request on a page when
        // sec-fetch headers are set for it, and it sends its own.
        .with_modify_headers(false)
        // Moves a fake mouse for about 8 s a page, and tries to solve CAPTCHAs.
        .with_enhancement(
            spider::configuration::CrawlEnhancement::PointerAssist,
            false,
        )
        .with_fingerprint(true)
        .with_dismiss_dialogs(true);
    website.configuration.disable_log = true;
    if cfg.bypass_csp {
        website.with_csp_bypass(true);
    }
    website.with_wait_for_idle_network0(Some(spider::configuration::WaitForIdleNetwork::new(
        Some(Duration::from_secs(cfg.chrome_network_idle_timeout_secs)),
    )));
    // Script-rendered pages go quiet on the network before they draw the result.
    website.with_wait_for_idle_dom(Some(WaitForSelector::new(
        Some(Duration::from_secs(
            cfg.chrome_network_idle_timeout_secs.min(CONTENT_WAIT_SECS),
        )),
        "body".to_string(),
    )));
    let default_timeout_ms = default_browser_timeout_ms(cfg);
    let timeout_ms = match (cfg.request_timeout_ms, timeout_policy) {
        (Some(timeout_ms), BrowserTimeoutPolicy::Exact) => timeout_ms,
        (Some(timeout_ms), BrowserTimeoutPolicy::FloorForBrowserWork) => {
            timeout_ms.max(default_timeout_ms)
        }
        (None, _) => default_timeout_ms,
    };
    website.with_request_timeout(Some(Duration::from_millis(timeout_ms)));
    if let Some(selector) = &cfg.chrome_wait_for_selector {
        website.with_wait_for_selector(Some(WaitForSelector::new(
            Some(Duration::from_secs(cfg.chrome_network_idle_timeout_secs)),
            selector.clone(),
        )));
    }
    website.with_screenshot(Some(if cfg.chrome_screenshot {
        ScreenShotConfig::new(
            ScreenshotParams::default(),
            false,
            true,
            Some(cfg.output_dir.clone()),
        )
    } else {
        ScreenShotConfig::new(ScreenshotParams::default(), false, false, None)
    }));
}

async fn spider_connection_url(
    remote_url: &str,
    websocket_url: &str,
    bearer_token: Option<&str>,
) -> Result<String, Box<dyn Error>> {
    cdp_spider_connection_url(remote_url, websocket_url, bearer_token)
        .await
        .map_err(|error| format!("failed to authenticate Spider Chrome: {error}").into())
}

pub(crate) async fn configure_spider_browser(
    cfg: &Config,
    mut website: Website,
    mode: RenderMode,
    timeout_policy: BrowserTimeoutPolicy,
) -> Result<Website, Box<dyn Error>> {
    if mode != RenderMode::Http
        && let Some(remote_url) = &cfg.chrome_remote_url
    {
        match resolve_cdp_ws_url(remote_url).await {
            Ok(ws_url) => {
                let bearer = std::env::var("AXON_CHROME_BEARER_TOKEN").ok();
                let connection = spider_connection_url(remote_url, &ws_url, bearer.as_deref())
                    .await
                    .map_err(|error| error.to_string());
                match connection {
                    Ok(connection_url) => {
                        if mode == RenderMode::Chrome {
                            // Spider redials a dead socket for ~40s and then
                            // crawls over HTTP, so prove the socket opens first.
                            connect_cdp_websocket(remote_url, &ws_url).await?;
                        }
                        website.with_chrome_connection(Some(connection_url));
                    }
                    Err(error) if mode == RenderMode::Chrome => return Err(error.into()),
                    Err(error) => {
                        log_warn(&error);
                    }
                }
            }
            Err(error)
                if std::env::var("AXON_CHROME_BEARER_TOKEN")
                    .is_ok_and(|token| !token.is_empty()) =>
            {
                return Err(format!("authenticated Chrome discovery failed: {error}").into());
            }
            Err(error) => {
                // Leaving the dead endpoint configured would make spider redial
                // it (~11 attempts) and then degrade to a browserless HTTP
                // crawl. Skipping the connection lets spider launch a local
                // Chrome instead (bead axon_rust-nkh6y).
                log_warn(&format!(
                    "remote chrome is unreachable; using local Chrome launcher for this render: \
                     {error}"
                ));
            }
        }
    }
    apply_spider_browser_defaults_with_timeout(cfg, &mut website, mode, timeout_policy);
    if matches!(mode, RenderMode::Chrome) {
        website = website
            .build()
            .map_err(|error| format!("failed to build website with chrome settings: {error}"))?;
    }
    Ok(website)
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
