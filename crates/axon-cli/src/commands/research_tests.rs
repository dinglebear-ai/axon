use super::*;
use axon_api::source::{JobKind, JobListRequest};
use axon_core::config::CommandKind;
use axon_core::llm::LlmBackendKind;

/// The context has no workers, so a queued job stays queued and nothing is
/// fetched. The mock server has no LLM endpoint, so research uses its fallback
/// summary.
#[tokio::test]
async fn run_research_indexes_results_only_with_auto_source() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = httpmock::MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(serde_json::json!({
                "results": [{"url": "http://127.0.0.1:9/page", "title": "t", "content": "c"}]
            }));
        })
        .await;
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut cfg = Config {
        command: CommandKind::Research,
        positional: vec!["rust async".to_string()],
        searxng_url: server.base_url(),
        sqlite_path: tmp.path().join("jobs.db"),
        research_full_content: false,
        llm_backend: LlmBackendKind::OpenAiCompat,
        openai_base_url: server.base_url(),
        openai_model: "test-model".to_string(),
        ..Config::test_default()
    };
    let ctx = ServiceContext::new(std::sync::Arc::new(cfg.clone()))
        .await
        .expect("service context");

    for (auto_source, expected_jobs) in [(false, 0), (true, 1)] {
        cfg.search_auto_source = auto_source;
        run_research(&cfg, &ctx).await.expect("research");
        let jobs = ctx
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
            .expect("list jobs");
        assert_eq!(jobs.items.len(), expected_jobs, "auto_source={auto_source}");
    }
}
