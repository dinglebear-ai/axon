//! One source identity shared by crawl, single-page and map runs: a run that
//! covers part of a site must not lose or block the pages it did not cover.
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axon_adapters::boundary::{
    FakeAdapterProviders, FetchProvider, RenderProvider, Result as AdapterResult,
};
use axon_api::source::*;

const ROOT: &str = "https://docs.example.test";
const ALPHA: &str = "https://docs.example.test/alpha";
const BETA: &str = "https://docs.example.test/beta";

/// Serves a root page linking to two pages; listed URLs fail to fetch.
#[derive(Default)]
struct SiteFetch {
    failing: Mutex<BTreeSet<&'static str>>,
}

impl SiteFetch {
    fn fail(&self, urls: &[&'static str]) {
        *self.failing.lock().unwrap() = urls.iter().copied().collect();
    }
}

#[async_trait]
impl FetchProvider for SiteFetch {
    async fn fetch(&self, request: FetchRequest) -> AdapterResult<FetchedResource> {
        if self.failing.lock().unwrap().contains(request.uri.as_str()) {
            return Err(ApiError::new(
                "provider.test_fetch_failure",
                ErrorStage::Fetching,
                "injected page fetch failure",
            ));
        }
        let prose = "This documentation explains source generations and safe publication of searchable pages. ".repeat(8);
        let (status, body) = match request.uri.trim_end_matches('/') {
            ROOT => (
                200,
                format!(
                    "<html><body><p>{prose}</p><a href=\"/alpha\">alpha</a> <a href=\"/beta\">beta</a></body></html>"
                ),
            ),
            ALPHA | BETA => (
                200,
                format!(
                    "<html><body><h1>{}</h1><p>{prose}</p></body></html>",
                    request.uri
                ),
            ),
            _ => (404, String::new()),
        };
        let mut fetched = FakeAdapterProviders::new()
            .with_fetch_text(body.clone())
            .fetch(request)
            .await?;
        fetched.status = status;
        fetched.etag = None;
        fetched.bytes = Some(body.len() as u64);
        Ok(fetched)
    }

    async fn capabilities(&self) -> AdapterResult<ProviderCapability> {
        FetchProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

struct Site {
    fetch: Arc<SiteFetch>,
    harness: crate::test_support::SourceWebJobIdentityHarness,
}

impl Site {
    async fn new() -> Self {
        let fetch = Arc::new(SiteFetch::default());
        let render: Arc<dyn RenderProvider> = Arc::new(FakeAdapterProviders::new());
        let harness = Box::pin(crate::test_support::source_context_with_web_providers(
            fetch.clone(),
            render,
        ))
        .await
        .unwrap();
        Self { fetch, harness }
    }

    async fn run(&self, request: SourceRequest) -> anyhow::Result<SourceResult> {
        Box::pin(crate::source::index_source_with_auth(
            request,
            self.harness.ctx(),
            Some(AuthSnapshot::trusted_system("web-partial-test")),
        ))
        .await
    }

    async fn committed(&self, source_id: &SourceId) -> SourceManifest {
        let generation = self
            .harness
            .ledger()
            .committed_generation(source_id.clone())
            .await
            .unwrap()
            .expect("committed generation");
        self.harness
            .ledger()
            .get_manifest(source_id.clone(), generation)
            .await
            .unwrap()
            .expect("committed manifest")
    }

    /// URLs whose vectors are visible in `generation`.
    async fn live_urls(&self, result: &SourceResult) -> BTreeSet<String> {
        let manifest = self.committed(&result.source_id).await;
        let generation = manifest.generation.0.trim_start_matches("gen_").to_string();
        let collection = self.harness.ctx().cfg().collection.clone();
        let points = self.harness.vectors().points(&collection).await;
        manifest
            .items
            .iter()
            .filter(|item| {
                points.iter().any(|point| {
                    let field = |name: &str| {
                        point.payload.get(name).map(|value| {
                            value
                                .as_str()
                                .map_or_else(|| value.to_string(), str::to_string)
                        })
                    };
                    field("source_item_key").as_deref() == Some(item.source_item_key.0.as_str())
                        && field("committed_generation")
                            .is_some_and(|value| value.trim_start_matches("gen_") == generation)
                })
            })
            .map(|item| item.canonical_uri.clone())
            .collect()
    }
}

fn request(scope: SourceScope) -> SourceRequest {
    let mut request = SourceRequest::new(ROOT);
    request.scope = Some(scope);
    request
        .options
        .values
        .insert("render_mode".to_string(), serde_json::json!("http"));
    request
}

fn map_request(urls: &[&str]) -> SourceRequest {
    let mut request = request(SourceScope::Map);
    request.embed = false;
    request
        .options
        .values
        .insert("map_urls".to_string(), serde_json::json!(urls));
    request
}

fn urls(urls: &[&str]) -> BTreeSet<String> {
    urls.iter().map(ToString::to_string).collect()
}

fn manifest_urls(manifest: &SourceManifest) -> BTreeSet<String> {
    manifest
        .items
        .iter()
        .map(|item| item.canonical_uri.clone())
        .collect()
}

#[tokio::test]
async fn first_crawl_publishes_without_the_page_that_failed_to_fetch() {
    let site = Site::new().await;
    site.fetch.fail(&[BETA]);
    let result = site.run(request(SourceScope::Site)).await.unwrap();
    assert_eq!(result.status, LifecycleStatus::CompletedDegraded);
    assert_eq!(
        manifest_urls(&site.committed(&result.source_id).await),
        urls(&[ROOT, ALPHA])
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| { warning.source_item_key.is_some() && warning.message.contains(BETA) }),
        "{:?}",
        result.warnings
    );

    site.fetch.fail(&[]);
    let retried = site.run(request(SourceScope::Site)).await.unwrap();
    assert_eq!(retried.status, LifecycleStatus::Completed);
    assert_eq!(site.live_urls(&retried).await, urls(&[ROOT, ALPHA, BETA]));
}

#[tokio::test]
async fn crawl_that_fetches_nothing_fails_without_publishing() {
    let site = Site::new().await;
    let mut only_alpha = request(SourceScope::Site);
    only_alpha.source = ALPHA.to_string();
    site.fetch.fail(&[ALPHA]);
    let source_id = crate::source::routing::resolve_source_route(&only_alpha)
        .unwrap()
        .route
        .source
        .source_id;
    let error = site.run(only_alpha).await.unwrap_err();
    let api = error.downcast_ref::<ApiError>().expect("typed error");
    assert_eq!(api.code.to_string(), "source.acquire.all_items_failed");
    assert!(api.retryable);
    assert!(
        api.message.contains("injected page fetch failure"),
        "{}",
        api.message
    );
    assert_eq!(
        site.harness
            .ledger()
            .committed_generation(source_id)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn known_page_that_fails_to_refetch_keeps_its_committed_content() {
    let site = Site::new().await;
    site.run(request(SourceScope::Site)).await.unwrap();
    site.fetch.fail(&[BETA]);
    let refreshed = site.run(request(SourceScope::Site)).await.unwrap();
    assert_eq!(refreshed.status, LifecycleStatus::CompletedDegraded);
    assert_eq!(site.live_urls(&refreshed).await, urls(&[ROOT, ALPHA, BETA]));
}

#[tokio::test]
async fn map_does_not_block_a_later_bounded_crawl() {
    let site = Site::new().await;
    let mapped = site.run(map_request(&[ROOT, ALPHA, BETA])).await.unwrap();
    let mut crawl = request(SourceScope::Site);
    crawl.limits.max_items = Some(1);
    let crawled = site.run(crawl).await.unwrap();
    assert_eq!(crawled.source_id, mapped.source_id);
    let manifest = site.committed(&crawled.source_id).await;
    assert_eq!(manifest.scope, SourceScope::Site);
    assert_eq!(manifest.items.len(), 1);
    assert_eq!(site.live_urls(&crawled).await.len(), 1);
}

#[tokio::test]
async fn map_after_crawl_lists_urls_and_leaves_crawled_pages_live() {
    let site = Site::new().await;
    let crawled = site.run(request(SourceScope::Site)).await.unwrap();
    let before = site.committed(&crawled.source_id).await;
    let mapped = site.run(map_request(&[ROOT, ALPHA])).await.unwrap();

    assert_eq!(mapped.status, LifecycleStatus::Completed);
    assert!(!mapped.graph.degraded);
    assert!(mapped.warnings.is_empty(), "{:?}", mapped.warnings);
    assert_eq!(mapped.counts.items_total, 2);
    assert_eq!(
        mapped.ledger.committed_generation,
        Some(before.generation.clone())
    );
    let listing = site
        .harness
        .ledger()
        .get_manifest(mapped.source_id.clone(), mapped.ledger.generation.clone())
        .await
        .unwrap()
        .expect("map listing manifest");
    assert_eq!(manifest_urls(&listing), urls(&[ROOT, ALPHA]));

    assert_eq!(site.committed(&crawled.source_id).await, before);
    assert_eq!(site.live_urls(&crawled).await, urls(&[ROOT, ALPHA, BETA]));
    let summary = site
        .harness
        .ledger()
        .get_source(crawled.source_id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary.counts.documents_total, 3);
    assert_eq!(summary.status, LifecycleStatus::Completed);
    let pool = site.harness.ctx().sqlite_pool().unwrap();
    let deletes: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM cleanup_debt WHERE kind='vector_delete'")
            .fetch_one(pool.as_ref())
            .await
            .unwrap();
    assert_eq!(deletes, 0, "a map must not queue vector deletion");

    // The listing's unpublished generation must not disturb the next crawl.
    let recrawled = site.run(request(SourceScope::Site)).await.unwrap();
    assert_eq!(recrawled.status, LifecycleStatus::Completed);
    assert_eq!(site.live_urls(&recrawled).await, urls(&[ROOT, ALPHA, BETA]));

    // The next listing queues the old one for removal, and only that one.
    site.run(map_request(&[ROOT, ALPHA])).await.unwrap();
    let pruned: Vec<String> =
        sqlx::query_scalar("SELECT generation_key FROM cleanup_debt WHERE kind='ledger_prune'")
            .fetch_all(pool.as_ref())
            .await
            .unwrap();
    assert_eq!(pruned, [mapped.ledger.generation.0]);
}

#[tokio::test]
async fn page_index_of_a_crawled_url_keeps_the_other_pages() {
    for refresh in [SourceRefreshPolicy::IfStale, SourceRefreshPolicy::Force] {
        let site = Site::new().await;
        site.run(request(SourceScope::Site)).await.unwrap();
        // A page run must not reach for the rest of the site either.
        site.fetch.fail(&[ALPHA, BETA]);
        let mut page = request(SourceScope::Page);
        page.refresh = refresh;
        page.limits.max_items = Some(1);
        let indexed = site.run(page).await.unwrap();
        assert_eq!(indexed.status, LifecycleStatus::Completed, "{refresh:?}");
        assert_eq!(site.live_urls(&indexed).await, urls(&[ROOT, ALPHA, BETA]));
    }
}
