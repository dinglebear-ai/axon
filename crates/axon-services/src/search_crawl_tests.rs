use super::*;
use crate::search::research_with_context;
use axon_api::source::{JobKind, JobListRequest};
use axon_core::http::LoopbackGuard;
use axon_core::llm::LlmBackendKind;
use httpmock::MockServer;
use std::sync::Arc;

const RESULT_URL: &str = "http://127.0.0.1:9/page";
const OPTS: SearchOptions = SearchOptions {
    limit: 1,
    offset: 0,
    time_range: None,
};

struct Fixture {
    cfg: Config,
    ctx: ServiceContext,
    _server: MockServer,
    _dir: tempfile::TempDir,
    _loopback: LoopbackGuard,
}

/// A mock SearXNG that returns one loopback URL. The context has no workers,
/// so a queued job stays queued and nothing is fetched. The mock server has no
/// LLM endpoint, so research uses its fallback summary.
async fn fixture() -> Fixture {
    let loopback = LoopbackGuard::allow();
    let server = MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(serde_json::json!({
                "results": [{"url": RESULT_URL, "title": "t", "content": "c"}]
            }));
        })
        .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = Config {
        searxng_url: server.base_url(),
        sqlite_path: dir.path().join("jobs.db"),
        research_full_content: false,
        llm_backend: LlmBackendKind::OpenAiCompat,
        openai_base_url: server.base_url(),
        openai_model: "test-model".to_string(),
        ..Config::test_default()
    };
    let ctx = ServiceContext::new(Arc::new(cfg.clone()))
        .await
        .expect("service context");
    Fixture {
        cfg,
        ctx,
        _server: server,
        _dir: dir,
        _loopback: loopback,
    }
}

impl Fixture {
    async fn stored_source_jobs(&self) -> usize {
        self.ctx
            .job_store()
            .expect("job store")
            .list(JobListRequest {
                status: None,
                kind: Some(JobKind::Source),
                source_id: None,
                watch_id: None,
                limit: Some(10),
                cursor: None,
            })
            .await
            .expect("list jobs")
            .items
            .len()
    }
}

#[tokio::test]
async fn search_without_auto_source_queues_nothing() {
    let f = fixture().await;
    let result = search_and_index_sources(&f.cfg, &f.ctx, "q", OPTS, false, None)
        .await
        .expect("search");

    assert_eq!(result.results.len(), 1);
    assert_eq!(result.source_index_status, "not_queued");
    assert!(result.source_jobs.is_empty());
    assert!(result.source_jobs_rejected.is_empty());
    assert_eq!(f.stored_source_jobs().await, 0);
}

#[tokio::test]
async fn search_with_auto_source_queues_one_job_per_result() {
    let f = fixture().await;
    let result = search_and_index_sources(&f.cfg, &f.ctx, "q", OPTS, true, None)
        .await
        .expect("search");

    assert_eq!(result.source_index_status, "queued");
    assert_eq!(result.source_jobs.len(), 1);
    assert_eq!(result.source_jobs[0].url, RESULT_URL);
    assert!(result.source_jobs_rejected.is_empty());
    assert_eq!(f.stored_source_jobs().await, 1);
}

#[tokio::test]
async fn research_without_auto_source_queues_nothing() {
    let f = fixture().await;
    let payload = research_with_context(&f.cfg, &f.ctx, "q", OPTS, None, false, None)
        .await
        .expect("research")
        .payload;

    assert_eq!(payload.search_results.len(), 1);
    assert!(payload.summary.is_some());
    assert_eq!(payload.source_index_status, "not_queued");
    assert!(payload.source_jobs.is_empty());
    assert!(payload.source_jobs_rejected.is_empty());
    assert_eq!(f.stored_source_jobs().await, 0);
}

#[tokio::test]
async fn research_with_auto_source_queues_one_job_per_result() {
    let f = fixture().await;
    let payload = research_with_context(&f.cfg, &f.ctx, "q", OPTS, None, true, None)
        .await
        .expect("research")
        .payload;

    assert_eq!(payload.source_index_status, "queued");
    assert_eq!(payload.source_jobs.len(), 1);
    assert_eq!(payload.source_jobs[0].url, RESULT_URL);
    assert!(payload.source_jobs_rejected.is_empty());
    assert_eq!(f.stored_source_jobs().await, 1);
}
