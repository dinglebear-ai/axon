use super::super::deterministic::{DeterministicExtractionEngine, ExtractRun};
use super::{
    ExtractWebConfig, FallbackConfig, PageCollectResult, all_fallback_attempts_failed,
    collect_page_results, run_single_url_extract,
};
use crate::http::{
    cdp_spider_connection_url, http_client, resolve_cdp_ws_url, ssrf_blacklist_patterns,
};
use spider::features::chrome_common::RequestInterceptConfiguration;
use spider::website::Website;
use std::error::Error;
use std::sync::Arc;

async fn spider_connection_url(
    remote_url: &str,
    websocket_url: &str,
    bearer_token: Option<&str>,
) -> Result<String, Box<dyn Error>> {
    cdp_spider_connection_url(remote_url, websocket_url, bearer_token)
        .await
        .map_err(|error| format!("failed to authenticate Spider Chrome: {error}").into())
}

/// Build a spider `Website` configured for single-page Chrome extraction.
///
/// Applies Chrome stealth, fingerprint patching, network intercept, CDP
/// connection, and network-idle wait. Returns `None` when `chrome_remote_url`
/// is absent — callers must fall back to the HTTP path in that case.
async fn build_chrome_extract_website(
    url: &str,
    wcfg: &ExtractWebConfig,
) -> Result<Option<Website>, Box<dyn Error>> {
    let Some(chrome_url) = wcfg.chrome_remote_url.as_deref() else {
        return Ok(None);
    };

    let resolved_url = resolve_cdp_ws_url(chrome_url).await?;
    let bearer = std::env::var("AXON_CHROME_BEARER_TOKEN").ok();
    let connection_url =
        spider_connection_url(chrome_url, &resolved_url, bearer.as_deref()).await?;

    let ssrf_patterns: Vec<spider::compact_str::CompactString> = ssrf_blacklist_patterns()
        .iter()
        .copied()
        .map(Into::into)
        .collect();

    let mut website = Website::new(url);
    website
        .with_limit(1)
        // with_depth(0) prevents spider from discovering/queuing outbound links on the
        // seed page even when limit=1. Without it, spider still runs link-find callbacks
        // for every href on the page — wasted work for a single-page fetch.
        .with_depth(0)
        .with_blacklist_url(Some(ssrf_patterns))
        .with_stealth(true)
        .with_modify_headers(false)
        .with_enhancement(
            spider::configuration::CrawlEnhancement::PointerAssist,
            false,
        )
        .with_fingerprint(true)
        .with_dismiss_dialogs(true)
        // `idle_network0` waits until the network is fully quiet for 500 ms —
        // essential for CSR frameworks (React/Vue) that run XHR/fetch after the
        // initial HTML load. `idle_network` (EventLoadingFinished) fires too early.
        .with_wait_for_idle_network0(Some(spider::configuration::WaitForIdleNetwork::new(Some(
            std::time::Duration::from_secs(wcfg.chrome_network_idle_timeout_secs),
        ))))
        .with_chrome_intercept(RequestInterceptConfiguration::new(true))
        .with_chrome_connection(Some(connection_url));

    if wcfg.bypass_csp {
        website.with_csp_bypass(true);
    }
    if wcfg.accept_invalid_certs {
        website.with_danger_accept_invalid_certs(true);
    }
    if let Some(ua) = wcfg.user_agent.as_deref() {
        website.with_user_agent(Some(ua));
    }
    if let Some(timeout_ms) = wcfg.request_timeout_ms {
        website.with_request_timeout(Some(std::time::Duration::from_millis(timeout_ms)));
    }
    let retries = wcfg.fetch_retries.min(255) as u8;
    website.with_retry(retries);

    website.configuration.disable_log = true;

    Ok(Some(website))
}

/// Fetch a single URL via headless Chrome and extract structured data from it.
///
/// Uses spider's Chrome path (`website.crawl()`) with stealth and fingerprint
/// patching. Falls back to the HTTP path when Chrome is not configured
/// (`chrome_remote_url` is `None`).
pub(super) async fn run_single_url_extract_chrome(
    url: &str,
    engine: Arc<DeterministicExtractionEngine>,
    cfg: &ExtractWebConfig,
    fallback_cfg: FallbackConfig,
) -> Result<ExtractRun, Box<dyn Error>> {
    let Some(mut website) = build_chrome_extract_website(url, cfg).await? else {
        // No Chrome configured — delegate to the HTTP path.
        return run_single_url_extract(
            url,
            http_client()?.clone(),
            engine,
            fallback_cfg,
            &cfg.custom_headers,
            cfg.user_agent.as_deref(),
        )
        .await;
    };

    let mut rx = website.subscribe(16);

    // Spider's canonical single-page Chrome fetch pattern:
    // tokio::join! runs crawl and collection concurrently on the same thread
    // (no tokio::spawn / no Send bound required).
    //
    // `sub` reads pages in arrival order. When the broadcast sender is dropped
    // (via website.unsubscribe() inside `crawl`), rx.recv() returns Err and the
    // loop exits cleanly — no race between a "done" signal and buffered pages.
    let crawl = async move {
        website.crawl().await;
        website.unsubscribe(); // drops the broadcast sender → signals EOF to rx
    };

    let sub = async move {
        let mut pages: Vec<spider::page::Page> = Vec::new();
        while let Ok(page) = rx.recv().await {
            pages.push(page);
        }
        pages
    };

    let ((), pages) = tokio::join!(crawl, sub);

    // Feed collected pages back through collect_page_results via a replay channel.
    // For a single-URL Chrome extract we expect exactly 1 page.
    let http = http_client()?.clone();
    let (replay_tx, replay_rx) =
        tokio::sync::broadcast::channel::<spider::page::Page>(pages.len().max(1));
    for page in pages {
        let _ = replay_tx.send(page);
    }
    drop(replay_tx); // signal EOF immediately

    let PageCollectResult {
        results,
        pages_visited,
        pages_with_data,
        metrics,
        parser_hits,
    } = collect_page_results(replay_rx, http, Arc::clone(&engine), fallback_cfg)
        .await
        .map_err(|error| -> Box<dyn Error> { error.into() })?;

    if all_fallback_attempts_failed(&metrics, &results) {
        return Err("all LLM fallback extraction attempts failed".into());
    }

    Ok(ExtractRun {
        start_url: url.to_string(),
        pages_visited,
        pages_with_data,
        results,
        metrics,
        parser_hits,
    })
}

#[cfg(test)]
#[path = "chrome_tests.rs"]
mod tests;
