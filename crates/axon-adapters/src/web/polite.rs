//! Polite reading: one request at a time per host, with pauses.
//!
//! A plan that sets `respect_robots` or `delay_ms` sends every request,
//! discovery and acquisition alike, through [`PoliteProvider`]. It waits its
//! turn on the host, waits out the pause, and stops asking once the host
//! answers HTTP 429 or refuses a second page with HTTP 403. `respect_robots`
//! adds the site's robots.txt rules and Crawl-delay.
//!
//! `exclude_hosts` uses the same provider, without the waiting: it refuses a
//! request to an excluded host and passes the list on, so the inner provider
//! can check each redirect.
//!
//! Host state lives in the adapter, so it covers the overlapping acquisition
//! waves of one job and every job in the same process, but not other processes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axon_api::source::*;
use base64::Engine as _;
use texting_robots::Robot;
use tokio::sync::OwnedMutexGuard;

use super::options;
use crate::adapter::Result;
use crate::boundary::{FetchProvider, RenderProvider};
use crate::providers::http_fetch::redirects::{EXCLUDED_HOST, excluded_host};

/// How long a host's robots.txt and refusals are remembered after its last
/// request.
const HOST_MEMORY: Duration = Duration::from_secs(60 * 60);
/// RFC 9309 asks crawlers to parse at least this much of robots.txt.
const MAX_ROBOTS_BYTES: usize = 500 * 1024;

pub(super) type PoliteHosts = Arc<Mutex<HashMap<String, Arc<tokio::sync::Mutex<Host>>>>>;

#[derive(Default)]
pub(super) struct Host {
    /// Rules for the named agent.
    robots: Option<(String, Robot)>,
    last_request: Option<Instant>,
    /// First page that answered 403.
    forbidden: Option<String>,
    /// Status that made us stop.
    refused: Option<u16>,
}

/// Whether requests must take turns.
fn requested(values: &MetadataMap) -> bool {
    options::respect_robots(values) || !options::delay(values).is_zero()
}

/// Whether requests must go through [`PoliteProvider`].
pub(super) fn needed(values: &MetadataMap) -> bool {
    requested(values) || !options::exclude_hosts(values).is_empty()
}

#[derive(Clone)]
pub(super) struct PoliteProvider {
    fetch: Arc<dyn FetchProvider>,
    render: Arc<dyn RenderProvider>,
    hosts: PoliteHosts,
    take_turns: bool,
    exclude_hosts: Vec<String>,
    delay: Duration,
    /// Name to look up in robots.txt; `None` leaves robots.txt unread.
    robots_agent: Option<String>,
}

impl PoliteProvider {
    pub(super) fn new(
        fetch: Arc<dyn FetchProvider>,
        render: Arc<dyn RenderProvider>,
        hosts: PoliteHosts,
        values: &MetadataMap,
    ) -> Self {
        let user_agent = options::user_agent(values);
        let user_agent = user_agent
            .as_deref()
            .unwrap_or_else(|| axon_core::http::axon_ua());
        let agent = user_agent.split('/').next().unwrap_or_default().to_string();
        Self {
            fetch,
            render,
            hosts,
            take_turns: requested(values),
            exclude_hosts: options::exclude_hosts(values),
            delay: options::delay(values),
            robots_agent: options::respect_robots(values).then_some(agent),
        }
    }

    /// Check a request before it is sent and, for a polite read, wait its turn.
    async fn admit(&self, uri: &str, metadata: &mut MetadataMap) -> Result<Option<Turn>> {
        if let Some(reason) = excluded_host(uri, &self.exclude_hosts) {
            return Err(polite_error(EXCLUDED_HOST, reason));
        }
        if !self.exclude_hosts.is_empty() {
            metadata.insert(
                "exclude_hosts".to_string(),
                serde_json::json!(self.exclude_hosts),
            );
        }
        if !self.take_turns {
            return Ok(None);
        }
        self.turn(uri, metadata).await.map(Some)
    }

    /// Wait until this host may be asked for `uri`. The host stays locked
    /// until the returned guard is dropped.
    async fn turn(&self, uri: &str, metadata: &MetadataMap) -> Result<Turn> {
        let url = url::Url::parse(uri)
            .map_err(|error| polite_error("web.acquire.invalid_uri", error.to_string()))?;
        let name = url[url::Position::BeforeHost..url::Position::AfterPort].to_string();
        let host = {
            let mut hosts = self.hosts.lock().unwrap_or_else(|error| error.into_inner());
            hosts.retain(|_, host| {
                // A locked host is in use.
                host.try_lock().map_or(true, |host| {
                    host.last_request
                        .is_none_or(|last| last.elapsed() < HOST_MEMORY)
                })
            });
            hosts.entry(name.clone()).or_default().clone()
        };
        let mut turn = Turn {
            host: host.lock_owned().await,
            name,
        };
        if let Some(status) = turn.host.refused {
            return Err(turn.refusal(status));
        }
        if turn.host.forbidden.as_deref() == Some(uri) {
            return Err(polite_error(
                "web.fetch.error_status",
                format!("{} already answered HTTP 403 for this page", turn.name),
            )
            .with_context("status", "403"));
        }
        let mut delay = self.delay;
        if let Some(agent) = &self.robots_agent {
            if !matches!(&turn.host.robots, Some((known, _)) if known == agent) {
                turn.pause(delay).await;
                let robots = self.read_robots(&url, agent, metadata, &mut turn).await?;
                turn.host.robots = Some((agent.clone(), robots));
            }
            if let Some((_, robots)) = &turn.host.robots {
                if !robots.allowed(uri) {
                    return Err(polite_error(
                        "web.robots.disallowed",
                        format!("robots.txt of {} disallows this page", turn.name),
                    ));
                }
                let crawl_delay = robots.delay.unwrap_or_default();
                delay = delay.max(Duration::try_from_secs_f32(crawl_delay).unwrap_or_default());
            }
        }
        turn.pause(delay).await;
        Ok(turn)
    }

    /// Per RFC 9309 a missing robots.txt allows everything, and one that cannot
    /// be read because of a server or network error allows nothing.
    async fn read_robots(
        &self,
        url: &url::Url,
        agent: &str,
        metadata: &MetadataMap,
        turn: &mut Turn,
    ) -> Result<Robot> {
        let unavailable = |cause: String| {
            let mut error = polite_error(
                "web.robots.unavailable",
                format!("could not read robots.txt, so the site was not read: {cause}"),
            );
            error.retryable = true;
            error
        };
        let uri = url[..url::Position::BeforePath].to_string() + "/robots.txt";
        let result = self
            .fetch
            .fetch(FetchRequest {
                uri: uri.clone(),
                method: "GET".to_string(),
                headers: RedactedHeaders {
                    headers: Vec::new(),
                },
                body: None,
                timeout_ms: None,
                max_bytes: None,
                credential_refs: Vec::new(),
                metadata: metadata.clone(),
            })
            .await;
        turn.settle(&uri, fetch_status(&result));
        if let Some(status) = turn.host.refused {
            return Err(turn.refusal(status));
        }
        let fetched = result.map_err(|error| {
            if error.code.0 == EXCLUDED_HOST {
                return error;
            }
            unavailable(error.message)
        })?;
        let body = match fetched.content {
            _ if fetched.status >= 500 => {
                return Err(unavailable(format!("HTTP {}", fetched.status)));
            }
            _ if fetched.status >= 300 => Vec::new(),
            ContentRef::InlineText { text } => text.into_bytes(),
            ContentRef::InlineBytes { bytes_base64, .. } => {
                base64::engine::general_purpose::STANDARD
                    .decode(bytes_base64)
                    .map_err(|error| unavailable(error.to_string()))?
            }
            _ => return Err(unavailable("unexpected response body".to_string())),
        };
        Robot::new(agent, &body[..body.len().min(MAX_ROBOTS_BYTES)])
            .map_err(|error| unavailable(error.to_string()))
    }
}

struct Turn {
    host: OwnedMutexGuard<Host>,
    name: String,
}

impl Turn {
    async fn pause(&mut self, delay: Duration) {
        if let Some(last) = self.host.last_request {
            tokio::time::sleep(delay.saturating_sub(last.elapsed())).await;
        }
        // Also covers a request that is dropped before it settles.
        self.host.last_request = Some(Instant::now());
    }

    /// Record an answer, and stop the host when it means the site wants us gone.
    fn settle(&mut self, uri: &str, status: Option<u64>) {
        self.host.last_request = Some(Instant::now());
        match status {
            Some(429) => self.host.refused = Some(429),
            Some(403) if self.host.forbidden.is_some() => self.host.refused = Some(403),
            Some(403) => self.host.forbidden = Some(uri.to_string()),
            _ => {}
        }
    }

    /// The error for a page that was not requested. It is retryable, because a
    /// final failure can remove the page's indexed copy.
    fn refusal(&self, status: u16) -> ApiError {
        let mut error = polite_error(
            "web.site.refused",
            format!(
                "{} refused us with HTTP {status}; stopped reading it",
                self.name
            ),
        );
        error.retryable = true;
        error
    }
}

fn polite_error(code: &str, message: String) -> ApiError {
    let mut error = ApiError::new(code, ErrorStage::Fetching, message);
    error.retryable = false;
    error
}

fn error_status(error: &ApiError) -> Option<u64> {
    error.details.get("status")?.parse().ok()
}

fn fetch_status(result: &Result<FetchedResource>) -> Option<u64> {
    match result {
        Ok(page) => Some(u64::from(page.status)),
        Err(error) => error_status(error),
    }
}

#[async_trait]
impl FetchProvider for PoliteProvider {
    async fn fetch(&self, mut request: FetchRequest) -> Result<FetchedResource> {
        let uri = request.uri.clone();
        let turn = self.admit(&uri, &mut request.metadata).await?;
        let result = self.fetch.fetch(request).await;
        if let Some(mut turn) = turn {
            turn.settle(&uri, fetch_status(&result));
        }
        result
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        self.fetch.capabilities().await
    }
}

#[async_trait]
impl RenderProvider for PoliteProvider {
    async fn render(&self, mut request: RenderRequest) -> Result<RenderedResource> {
        let uri = request.uri.clone();
        let Some(mut turn) = self.admit(&uri, &mut request.metadata).await? else {
            return self.render.render(request).await;
        };
        // Spider retries 403 and 429 inside one render.
        request
            .metadata
            .insert("fetch_retries".to_string(), serde_json::json!(0));
        let result = self.render.render(request).await;
        let status = match &result {
            Ok(page) => page.metadata.get("web_status").and_then(|v| v.as_u64()),
            Err(error) => error_status(error),
        };
        turn.settle(&uri, status);
        result
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        self.render.capabilities().await
    }
}

#[cfg(test)]
#[path = "polite_tests.rs"]
mod tests;
