use super::*;
use axon_api::source::JobListRequest;
use axon_core::http::LoopbackGuard;
use httpmock::MockServer;
use std::sync::Arc;

/// Search a mock SearXNG that returns one loopback URL. The context has no
/// workers, so a queued job stays queued and nothing is fetched. Returns the
/// search result and the number of jobs in the store.
async fn search_one_result(auto_source: bool) -> (SearchAndSourceIndexResult, usize) {
    let _loopback = LoopbackGuard::allow();
    let server = MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(serde_json::json!({
                "results": [{"url": "http://127.0.0.1:9/page", "title": "t", "content": "c"}]
            }));
        })
        .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = Config {
        searxng_url: server.base_url(),
        sqlite_path: dir.path().join("jobs.db"),
        ..Config::test_default()
    };
    let ctx = ServiceContext::new(Arc::new(cfg.clone()))
        .await
        .expect("service context");
    let opts = SearchOptions {
        limit: 1,
        offset: 0,
        time_range: None,
    };

    let result = search_and_index_sources(&cfg, &ctx, "q", opts, auto_source, None)
        .await
        .expect("search");
    let jobs = ctx
        .job_store()
        .expect("job store")
        .list(JobListRequest {
            status: None,
            kind: None,
            source_id: None,
            watch_id: None,
            limit: Some(10),
            cursor: None,
        })
        .await
        .expect("list jobs");
    (result, jobs.items.len())
}

#[tokio::test]
async fn search_without_auto_source_queues_nothing() {
    let (result, stored_jobs) = search_one_result(false).await;

    assert_eq!(result.results.len(), 1);
    assert_eq!(result.source_index_status, "not_queued");
    assert!(result.source_jobs.is_empty());
    assert!(result.source_jobs_rejected.is_empty());
    assert_eq!(stored_jobs, 0);
}

#[tokio::test]
async fn search_with_auto_source_queues_one_job_per_result() {
    let (result, stored_jobs) = search_one_result(true).await;

    assert_eq!(result.source_index_status, "queued");
    assert_eq!(result.source_jobs.len(), 1);
    assert_eq!(result.source_jobs[0].url, "http://127.0.0.1:9/page");
    assert!(result.source_jobs_rejected.is_empty());
    assert_eq!(stored_jobs, 1);
}
