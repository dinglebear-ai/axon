//! Classification for renderer failures.
use super::*;
use crate::providers::http_fetch::redirects::EXCLUDED_HOST;

/// Classification of a `scrape_to_result` failure, derived from its
/// `Box<dyn Error>` message text — the underlying axon-crawl error carries no
/// typed status to match on (unlike `HttpFetchProvider`, which classifies a
/// real `reqwest::StatusCode`). Mirrors the same three-way health mapping: a
/// transient timeout is `Degraded`, a rate-limited response is `Cooling`,
/// everything else (5xx, connection failure, SSRF rejection) is `Unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RenderFailureClass {
    Timeout,
    RateLimited,
    Transient,
    BrowserUnavailable,
    Fatal,
}

pub(crate) fn classify_render_error(message: &str) -> RenderFailureClass {
    let lower = message.to_ascii_lowercase();
    if lower.contains("chrome did not render")
        || lower.contains("failed to configure browser")
        || lower.contains("connect to chrome at")
        || lower.contains("connecting to chrome at")
    {
        RenderFailureClass::BrowserUnavailable
    } else if lower.contains("http 429") || lower.contains("rate limit") {
        RenderFailureClass::RateLimited
    } else if lower.contains("timeout") || lower.contains("timed out") {
        RenderFailureClass::Timeout
    } else if lower.contains("http 5")
        || (lower.contains("direct fetch fallback failed") && !lower.contains("ssrf"))
    {
        RenderFailureClass::Transient
    } else {
        RenderFailureClass::Fatal
    }
}

impl ChromeRenderProvider {
    /// Record a failed render in provider health and build its typed error.
    pub(super) async fn record_render_failure(&self, message: String) -> ApiError {
        // The caller's own rule stopped this render, so the provider is healthy.
        if message.contains("did not contact excluded host") {
            return self.error(EXCLUDED_HOST, message);
        }
        let (code, retry) = match classify_render_error(&message) {
            RenderFailureClass::Timeout => ("render.timeout", Some(RetryScope::Item)),
            RenderFailureClass::RateLimited => {
                for _ in 1..HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES {
                    self.health
                        .record_failure("render.rate_limited", true)
                        .await;
                }
                ("render.rate_limited", Some(RetryScope::Provider))
            }
            RenderFailureClass::Transient => ("render.transient", Some(RetryScope::Item)),
            RenderFailureClass::BrowserUnavailable => {
                ("render.browser_unavailable", Some(RetryScope::Item))
            }
            RenderFailureClass::Fatal => ("render.fatal", None),
        };
        self.health.record_failure(code, retry.is_some()).await;
        let answer = message
            .strip_prefix("scrape failed: HTTP ")
            .and_then(|rest| rest.split_once(" for "))
            .map(|(status, url)| (status.to_string(), url.to_string()));
        let mut error = self.error(code, message);
        if let Some((status, url)) = answer {
            error = error
                .with_context("status", status)
                .with_context("final_uri", url);
        }
        match retry {
            Some(scope) => error.with_retry_policy(RetryPolicy::retryable(scope)),
            None => error,
        }
    }
}
