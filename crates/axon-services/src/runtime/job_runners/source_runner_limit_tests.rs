//! Page limits and politeness options must survive the trip from a detached
//! request, through the stored job row, to the worker that runs it.
use super::*;
use async_trait::async_trait;
use axon_adapters::boundary::{
    FakeAdapterProviders, FetchProvider, RenderProvider, Result as AdapterResult,
};
use axon_api::source::*;
use std::sync::Mutex;

/// A site whose root links to one more page, recording every page body served.
struct TwoPageSite {
    capabilities: FakeAdapterProviders,
    served: Mutex<Vec<String>>,
    robots: Option<&'static str>,
    rate_limits_second: bool,
}

#[async_trait]
impl FetchProvider for TwoPageSite {
    async fn fetch(&self, request: FetchRequest) -> AdapterResult<FetchedResource> {
        let path = url::Url::parse(&request.uri).unwrap().path().to_string();
        let page = matches!(path.as_str(), "/" | "/second");
        if page {
            self.served.lock().unwrap().push(path.clone());
        }
        if path == "/second" && self.rate_limits_second {
            return Err(ApiError::new(
                "fetch.rate_limited",
                ErrorStage::Fetching,
                "provider returned HTTP 429",
            )
            .with_context("status", "429"));
        }
        let robots = self.robots.filter(|_| path == "/robots.txt");
        let body = if let Some(robots) = robots {
            robots.to_string()
        } else if page {
            format!(
                "<html><body><a href=\"/second\">second</a><p>Page {path} has complete useful \
                 text for checking that stored page limits are enforced.</p></body></html>"
            )
        } else {
            String::new()
        };
        Ok(FetchedResource {
            uri: request.uri.clone(),
            final_uri: request.uri,
            status: if page || robots.is_some() { 200 } else { 404 },
            bytes: Some(body.len() as u64),
            content: ContentRef::InlineText { text: body },
            headers: RedactedHeaders {
                headers: Vec::new(),
            },
            fetched_at: Timestamp("2026-08-01T00:00:00Z".to_string()),
            etag: None,
            redirect_chain: Vec::new(),
            metadata: MetadataMap::new(),
        })
    }

    async fn capabilities(&self) -> AdapterResult<ProviderCapability> {
        FetchProvider::capabilities(&self.capabilities).await
    }
}

#[async_trait]
impl RenderProvider for TwoPageSite {
    async fn render(&self, request: RenderRequest) -> AdapterResult<RenderedResource> {
        self.capabilities.render(request).await
    }

    async fn capabilities(&self) -> AdapterResult<ProviderCapability> {
        RenderProvider::capabilities(&self.capabilities).await
    }
}

/// Enqueue the way a detached caller does, then run the stored job.
async fn run_detached_site(limits: SourceLimits) -> (SourceResult, Vec<String>) {
    let mut request = SourceRequest::new("https://two-pages.example.test/");
    request.scope = Some(SourceScope::Site);
    request.limits = limits;
    Box::pin(run_detached_request(request, None, false)).await
}

async fn run_detached_request(
    mut request: SourceRequest,
    robots: Option<&'static str>,
    rate_limits_second: bool,
) -> (SourceResult, Vec<String>) {
    let site = Arc::new(TwoPageSite {
        capabilities: FakeAdapterProviders::new(),
        served: Mutex::new(Vec::new()),
        robots,
        rate_limits_second,
    });
    let harness = Box::pin(crate::test_support::source_context_with_web_providers(
        site.clone(),
        site.clone(),
    ))
    .await
    .unwrap();
    let store = SqliteUnifiedJobStore::new((*harness.ctx().sqlite_pool().unwrap()).clone());

    request
        .options
        .values
        .insert("render_mode".to_string(), serde_json::json!("http"));
    let queued = Box::pin(crate::source::enqueue::enqueue_source(
        request,
        &store,
        Some(AuthSnapshot::trusted_system("stored-limit-test")),
    ))
    .await
    .unwrap();
    let job_id = queued.job.expect("detached job").job_id;
    let result = Box::pin(run_stored_job(harness.ctx(), &store, job_id)).await;
    let mut served = site.served.lock().unwrap().clone();
    served.sort();
    served.dedup();
    (result, served)
}

/// Reload a queued request from its job row and run it the way the worker does.
async fn run_stored_job(
    ctx: &ServiceContext,
    store: &SqliteUnifiedJobStore,
    job_id: JobId,
) -> SourceResult {
    let stored: String = sqlx::query_scalar("SELECT request_json FROM jobs WHERE job_id = ?")
        .bind(job_id.0.to_string())
        .fetch_one(store.sqlite_pool())
        .await
        .unwrap();
    let request_json: serde_json::Value = serde_json::from_str(&stored).unwrap();
    let source_request =
        serde_json::from_value(request_json["source_request"].clone()).expect("stored request");
    let claimed = UnifiedClaimedJob {
        job_id,
        kind: JobKind::Source,
        attempt: 1,
        request_json: Some(request_json),
        config_snapshot_id: None,
        auth_snapshot: AuthSnapshot::trusted_system("stored-limit-test"),
    };
    Box::pin(run_source_request_with_context(
        &claimed,
        source_request,
        ctx,
    ))
    .await
    .expect("stored source job runs")
}

fn max_pages(pages: u64) -> SourceLimits {
    SourceLimits {
        max_pages: Some(pages),
        ..SourceLimits::default()
    }
}

#[tokio::test]
async fn worker_enforces_the_page_limit_stored_with_a_detached_job() {
    let (unlimited, pages) = Box::pin(run_detached_site(SourceLimits::default())).await;
    assert_eq!(unlimited.counts.documents_total, 2, "fixture has two pages");
    assert_eq!(pages, ["/", "/second"]);

    let (limited, pages) = Box::pin(run_detached_site(max_pages(1))).await;
    assert_eq!(limited.counts.items_total, 1);
    assert_eq!(limited.counts.documents_total, 1);
    assert_eq!(pages.len(), 1, "exactly one page may be fetched: {pages:?}");
}

/// `0` is the documented "uncapped" value, not a request for nothing.
#[tokio::test]
async fn stored_zero_page_limit_means_uncapped() {
    let (result, _) = Box::pin(run_detached_site(max_pages(0))).await;
    assert_eq!(result.counts.documents_total, 2);
}

#[tokio::test]
async fn crawl_that_indexes_nothing_completes_degraded_with_a_reason() {
    let (result, _) = Box::pin(run_detached_site(SourceLimits {
        max_items: Some(0),
        ..SourceLimits::default()
    }))
    .await;
    assert_eq!(result.counts.documents_total, 0);
    assert_eq!(result.status, LifecycleStatus::CompletedDegraded);
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.code == "source.index.no_documents")
    );
}

/// The worker refuses a request that carries server-owned options, so a page
/// queued from a search result must not store them.
#[tokio::test]
async fn worker_accepts_a_page_queued_from_a_search_result() {
    let site = Arc::new(TwoPageSite {
        capabilities: FakeAdapterProviders::new(),
        served: Mutex::new(Vec::new()),
        robots: None,
        rate_limits_second: false,
    });
    let harness = Box::pin(crate::test_support::source_context_with_web_providers(
        site.clone(),
        site.clone(),
    ))
    .await
    .unwrap();
    let ctx = harness.ctx();
    let store = SqliteUnifiedJobStore::new((*ctx.sqlite_pool().unwrap()).clone());
    let mut cfg = ctx.cfg().clone();
    cfg.render_mode = axon_core::config::RenderMode::Http;

    let job = Box::pin(crate::search_source_index::enqueue_web_source_auto_index(
        &cfg,
        ctx,
        "https://two-pages.example.test/",
        SourceScope::Page,
        1,
        0,
        true,
        "search",
        None,
    ))
    .await
    .unwrap();
    let result = Box::pin(run_stored_job(ctx, &store, job.job_id)).await;

    assert_eq!(result.counts.documents_total, 1, "{:?}", result.warnings);
}

/// The body REST, MCP and `axon crawl --request-file` all parse and project.
fn crawl_request(options: serde_json::Value) -> SourceRequest {
    let request: CrawlRequest = serde_json::from_value(serde_json::json!({
        "inputs": [{"input": "https://two-pages.example.test/"}],
        "options": {"options": {"values": options}}
    }))
    .unwrap();
    project_crawl(&request).unwrap().remove(0)
}

fn has_warning(result: &SourceResult, code: &str) -> bool {
    result.warnings.iter().any(|warning| warning.code == code)
}

#[tokio::test]
async fn worker_obeys_the_robots_option_stored_with_a_detached_job() {
    let robots = Some("User-agent: *\nDisallow: /second\n");
    let request = crawl_request(serde_json::json!({"respect_robots": true}));
    let (result, pages) = Box::pin(run_detached_request(request, robots, false)).await;
    assert_eq!(pages, ["/"]);
    assert!(has_warning(&result, "web.robots.disallowed"));

    let request = crawl_request(serde_json::json!({}));
    let (_, pages) = Box::pin(run_detached_request(request, robots, false)).await;
    assert_eq!(pages, ["/", "/second"], "robots.txt stays opt-in");
}

#[tokio::test]
async fn worker_keeps_pages_and_reports_the_page_that_stopped_a_polite_crawl() {
    let request = crawl_request(serde_json::json!({"delay_ms": 10}));
    let (result, _) = Box::pin(run_detached_request(request, None, true)).await;
    assert_eq!(result.counts.documents_total, 1);
    assert!(has_warning(&result, "web.fetch.error_status"));
}

/// The body `POST /v1/sources` parses. A job that could read no page at all
/// fails, and its error names the first cause.
#[tokio::test]
#[should_panic(expected = "first failure: web.fetch.excluded_host")]
async fn worker_obeys_the_excluded_hosts_stored_with_a_detached_job() {
    let request = serde_json::from_value(serde_json::json!({
        "source": "https://two-pages.example.test/",
        "options": {"values": {"exclude_hosts": ["example.test"]}}
    }))
    .unwrap();
    Box::pin(run_detached_request(request, None, false)).await;
}
