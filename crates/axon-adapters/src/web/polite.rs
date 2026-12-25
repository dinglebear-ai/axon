//! Polite reading: one request at a time per host, with pauses.
//!
//! A plan that sets `respect_robots` or `delay_ms` sends every request,
//! discovery and acquisition alike, through [`PoliteProvider`]. It waits its
//! turn on the host, waits out the pause, and stops asking once the host
//! answers HTTP 429 or refuses a second page with HTTP 403. `respect_robots`
//! adds the site's robots.txt rules and Crawl-delay. A fetch does this again
//! for every redirect. A renderer follows redirects itself, so only its final
//! answer is recorded, against the host that gave it.
//!
//! `exclude_hosts` uses the same provider, without the waiting: it refuses a
//! request to an excluded host and passes the list on, so the inner provider
//! can check each redirect.
//!
//! Host state lives in the adapter, so it covers the overlapping acquisition
//! waves of one job and every job in the same process, but not other processes.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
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
use crate::providers::http_fetch::MAX_REDIRECTS;
use crate::providers::http_fetch::redirects::{EXCLUDED_HOST, ONE_HOP, excluded_host};
use crate::web_engine::engine::url_utils::apex_host;

/// How long a host's robots.txt and refusals are remembered after its last
/// request.
const HOST_MEMORY: Duration = Duration::from_secs(60 * 60);
/// RFC 9309 asks crawlers to parse at least this much of robots.txt.
const MAX_ROBOTS_BYTES: usize = 500 * 1024;
/// A site that asks for longer pauses is not read.
const MAX_CRAWL_DELAY: Duration = Duration::from_secs(60);

pub(super) type PoliteHosts = Arc<Mutex<HashMap<String, Arc<Host>>>>;

#[derive(Default)]
pub(super) struct Host {
    /// Rules for each agent and origin, or why they could not be read. Reading
    /// them can take turns on any host, so never lock this while holding a turn.
    robots: tokio::sync::Mutex<HashMap<(String, url::Origin), Result<Robot>>>,
    visits: Arc<tokio::sync::Mutex<Visits>>,
}

#[derive(Default)]
struct Visits {
    last_request: Option<Instant>,
    /// First page that answered 403.
    forbidden: Option<String>,
    /// Status that made us stop.
    refused: Option<u16>,
}

/// One site: its host without `www.` or a trailing dot, and its port.
fn site(url: &url::Url) -> String {
    let host = apex_host(url.host_str().unwrap_or_default().trim_end_matches('.'));
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    }
}

fn parse(uri: &str) -> Result<url::Url> {
    url::Url::parse(uri).map_err(|error| polite_error("web.acquire.invalid_uri", error.to_string()))
}

fn product_name(user_agent: &str) -> String {
    user_agent.split('/').next().unwrap_or_default().to_string()
}

/// Identifies a page whichever spelling of its address is used.
fn page_key(url: &url::Url) -> String {
    let path = url.path().trim_end_matches('/');
    format!("{}{path}?{}", site(url), url.query().unwrap_or_default())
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
    /// Name to look up in robots.txt, unless a request sends its own;
    /// `None` leaves robots.txt unread.
    robots_agent: Option<String>,
    /// During discovery, the requested page. The other addresses are guesses,
    /// and a 403 for a guess says nothing about the site.
    discovering: Option<String>,
}

impl PoliteProvider {
    pub(super) fn new(
        fetch: Arc<dyn FetchProvider>,
        render: Arc<dyn RenderProvider>,
        hosts: PoliteHosts,
        values: &MetadataMap,
        discovering: Option<&str>,
    ) -> Self {
        let user_agent = options::user_agent(values);
        let user_agent = user_agent
            .as_deref()
            .unwrap_or_else(|| axon_core::http::axon_ua());
        let agent = product_name(user_agent);
        Self {
            fetch,
            render,
            hosts,
            take_turns: requested(values),
            exclude_hosts: options::exclude_hosts(values),
            delay: options::delay(values),
            robots_agent: options::respect_robots(values).then_some(agent),
            discovering: discovering
                .and_then(|uri| parse(uri).ok())
                .map(|url| page_key(&url)),
        }
    }

    /// Refuse an excluded host, and pass the list on to the inner provider.
    fn check_host(&self, uri: &str, metadata: &mut MetadataMap) -> Result<()> {
        if let Some(reason) = excluded_host(uri, &self.exclude_hosts) {
            return Err(polite_error(EXCLUDED_HOST, reason));
        }
        if !self.exclude_hosts.is_empty() {
            metadata.insert(
                "exclude_hosts".to_string(),
                serde_json::json!(self.exclude_hosts),
            );
        }
        Ok(())
    }

    fn counts(&self, page: &str) -> bool {
        self.discovering
            .as_deref()
            .is_none_or(|start| start == page)
    }

    fn host(&self, name: &str) -> Arc<Host> {
        let mut hosts = self.hosts.lock().unwrap_or_else(|error| error.into_inner());
        hosts.retain(|_, host| {
            // A shared host or a locked turn is in use.
            Arc::strong_count(host) > 1
                || host.visits.try_lock().map_or(true, |visits| {
                    visits
                        .last_request
                        .is_none_or(|last| last.elapsed() < HOST_MEMORY)
                })
        });
        hosts.entry(name.to_string()).or_default().clone()
    }

    /// The name a request with these headers goes by in robots.txt.
    fn agent_for(&self, headers: &RedactedHeaders) -> Option<String> {
        let default = self.robots_agent.clone()?;
        let sent = headers
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case("user-agent"));
        Some(sent.map_or(default, |header| product_name(&header.value)))
    }

    /// Wait until this address may be requested for `page`, by its host and,
    /// when an `agent` is given, by the host's rules for it.
    async fn admit(
        &self,
        uri: &str,
        page: &str,
        metadata: &MetadataMap,
        agent: Option<&str>,
    ) -> Result<Turn> {
        let url = parse(uri)?;
        let name = site(&url);
        let host = self.host(&name);
        let mut delay = self.delay;
        if let Some(agent) = agent {
            let mut robots = host.robots.lock().await;
            let rules = match robots.entry((agent.to_string(), url.origin())) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(unread) => {
                    unread.insert(self.read_robots(&url, agent, metadata, &host).await)
                }
            };
            let rules = rules.as_ref().map_err(|error| error.clone())?;
            if !rules.allowed(uri) {
                return Err(polite_error(
                    "web.robots.disallowed",
                    format!("robots.txt of {name} disallows this page"),
                ));
            }
            let crawl_delay = rules.delay.unwrap_or_default();
            delay = delay.max(Duration::try_from_secs_f32(crawl_delay).unwrap_or_default());
        }
        let mut turn = Turn(host.visits.clone().lock_owned().await);
        if let Some(status) = turn.0.refused {
            return Err(refusal(&name, status));
        }
        if turn.0.forbidden.as_deref() == Some(page) {
            return Err(polite_error(
                "web.fetch.error_status",
                format!("{name} already answered HTTP 403 for this page"),
            )
            .with_context("status", "403"));
        }
        turn.pause(delay).await;
        Ok(turn)
    }

    /// Fetch one redirect at a time. Each host is released before the next one
    /// is waited for, so two hosts that redirect to each other cannot deadlock.
    async fn fetch_hops(
        &self,
        mut request: FetchRequest,
        reading_robots: bool,
    ) -> Result<FetchedResource> {
        let requested = request.uri.clone();
        let page = page_key(&parse(&requested)?);
        let counts = !reading_robots && self.counts(&page);
        let agent = self.agent_for(&request.headers).filter(|_| !reading_robots);
        request.metadata.insert(ONE_HOP.to_string(), true.into());
        let mut chain = Vec::new();
        loop {
            self.check_host(&request.uri, &mut request.metadata)?;
            let mut turn = self
                .admit(&request.uri, &page, &request.metadata, agent.as_deref())
                .await?;
            let result = self.fetch.fetch(request.clone()).await;
            let status = match &result {
                Ok(fetched) => Some(u64::from(fetched.status)),
                Err(error) => error_status(error),
            };
            turn.settle(&page, counts, status);
            drop(turn);
            let mut fetched = result?;
            // A redirect status without a target is the final answer.
            let next = fetched.redirect_chain.last().cloned();
            chain.append(&mut fetched.redirect_chain);
            match next {
                Some(next) if matches!(fetched.status, 301 | 302 | 303 | 307 | 308) => {
                    if chain.len() >= MAX_REDIRECTS {
                        return Err(polite_error(
                            "fetch.transport",
                            "too many redirects".to_string(),
                        ));
                    }
                    request.uri = next;
                }
                _ => {
                    fetched.uri = requested;
                    fetched.redirect_chain = chain;
                    fetched.metadata.remove(ONE_HOP);
                    return Ok(fetched);
                }
            }
        }
    }

    /// Per RFC 9309 a missing robots.txt allows everything, and one that cannot
    /// be read because of a server or network error allows nothing.
    async fn read_robots(
        &self,
        url: &url::Url,
        agent: &str,
        metadata: &MetadataMap,
        host: &Host,
    ) -> Result<Robot> {
        let unavailable = |cause: String| {
            let mut error = polite_error(
                "web.robots.unavailable",
                format!("could not read robots.txt, so the site was not read: {cause}"),
            );
            error.retryable = true;
            error
        };
        let request = FetchRequest {
            uri: url[..url::Position::BeforePath].to_string() + "/robots.txt",
            method: "GET".to_string(),
            headers: RedactedHeaders {
                headers: Vec::new(),
            },
            body: None,
            timeout_ms: None,
            max_bytes: None,
            credential_refs: Vec::new(),
            metadata: metadata.clone(),
        };
        let result = Box::pin(self.fetch_hops(request, true)).await;
        if let Some(status) = host.visits.lock().await.refused {
            return Err(refusal(&site(url), status));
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
        let robots = Robot::new(agent, &body[..body.len().min(MAX_ROBOTS_BYTES)])
            .map_err(|error| unavailable(error.to_string()))?;
        match robots.delay {
            Some(seconds) if seconds > MAX_CRAWL_DELAY.as_secs_f32() => Err(polite_error(
                "web.robots.crawl_delay_too_long",
                format!(
                    "robots.txt of {} asks for {seconds} s between requests, above the limit of \
                     {} s, so the site was not read",
                    site(url),
                    MAX_CRAWL_DELAY.as_secs()
                ),
            )),
            _ => Ok(robots),
        }
    }
}

struct Turn(OwnedMutexGuard<Visits>);

impl Turn {
    async fn pause(&mut self, delay: Duration) {
        if let Some(last) = self.0.last_request {
            tokio::time::sleep(delay.saturating_sub(last.elapsed())).await;
        }
        // Also covers a request that is dropped before it settles.
        self.0.last_request = Some(Instant::now());
    }

    /// Record an answer, and stop the host when it means the site wants us
    /// gone. `counts` says whether a 403 is about a page we were asked to read.
    fn settle(&mut self, page: &str, counts: bool, status: Option<u64>) {
        self.0.last_request = Some(Instant::now());
        match status {
            Some(429) => self.0.refused = Some(429),
            Some(403) if !counts => {}
            Some(403) if self.0.forbidden.is_some() => self.0.refused = Some(403),
            Some(403) => self.0.forbidden = Some(page.to_string()),
            _ => {}
        }
    }
}

/// The error for a page that was not requested. It is retryable, because a
/// final failure can remove the page's indexed copy.
fn refusal(name: &str, status: u16) -> ApiError {
    let mut error = polite_error(
        "web.site.refused",
        format!("{name} refused us with HTTP {status}; stopped reading it"),
    );
    error.retryable = true;
    error
}

fn polite_error(code: &str, message: String) -> ApiError {
    let mut error = ApiError::new(code, ErrorStage::Fetching, message);
    error.retryable = false;
    error
}

fn error_status(error: &ApiError) -> Option<u64> {
    error.details.get("status")?.parse().ok()
}

#[async_trait]
impl FetchProvider for PoliteProvider {
    async fn fetch(&self, mut request: FetchRequest) -> Result<FetchedResource> {
        if self.take_turns {
            return self.fetch_hops(request, false).await;
        }
        self.check_host(&request.uri, &mut request.metadata)?;
        self.fetch.fetch(request).await
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        self.fetch.capabilities().await
    }
}

#[async_trait]
impl RenderProvider for PoliteProvider {
    async fn render(&self, mut request: RenderRequest) -> Result<RenderedResource> {
        self.check_host(&request.uri, &mut request.metadata)?;
        if !self.take_turns {
            return self.render.render(request).await;
        }
        let url = parse(&request.uri)?;
        let page = page_key(&url);
        let mut turn = self
            .admit(
                &request.uri,
                &page,
                &request.metadata,
                self.robots_agent.as_deref(),
            )
            .await?;
        // Spider retries 403 and 429 inside one render.
        request
            .metadata
            .insert("fetch_retries".to_string(), serde_json::json!(0));
        let result = self.render.render(request).await;
        let (status, final_uri) = match &result {
            Ok(page) => (
                page.metadata.get("web_status").and_then(|v| v.as_u64()),
                Some(&page.final_uri),
            ),
            Err(error) => (error_status(error), error.details.get("final_uri")),
        };
        let target = final_uri
            .and_then(|uri| parse(uri).ok())
            .map(|url| site(&url))
            .filter(|target| *target != site(&url));
        if let Some(target) = target {
            turn.settle(&page, false, None);
            drop(turn);
            turn = Turn(self.host(&target).visits.clone().lock_owned().await);
        }
        turn.settle(&page, self.counts(&page), status);
        result
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        self.render.capabilities().await
    }
}

#[cfg(test)]
#[path = "polite_tests.rs"]
mod tests;
