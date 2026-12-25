use super::*;
use crate::schema::{AxonRequest, parse_axon_request};
use axon_core::http::LoopbackGuard;
use axon_services::context::ServiceContext;
use httpmock::MockServer;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::OnceCell;

/// Parse and run an MCP call against a mock SearXNG that returns `results`.
/// Returns the response data.
async fn call(action: &str, extra: Value, results: Value) -> Value {
    let _loopback = LoopbackGuard::allow();
    let searxng = MockServer::start_async().await;
    searxng
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(json!({ "results": results }));
        })
        .await;
    let temp = tempfile::tempdir().unwrap();
    let mut cfg = axon_core::config::Config::test_default();
    cfg.searxng_url = searxng.base_url();
    cfg.sqlite_path = temp.path().join("jobs.db");
    let context = ServiceContext::new(Arc::new(cfg.clone())).await.unwrap();
    let server = AxonMcpServer::new_with_service_context_cell(
        cfg,
        Arc::new(OnceCell::new_with(Some(Arc::new(context)))),
        Arc::new(OnceCell::new()),
    );

    let mut raw = json!({ "action": action, "query": "q", "response_mode": "inline" });
    raw.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let response = match parse_axon_request(raw.as_object().unwrap().clone()).expect("parse") {
        AxonRequest::Search(req) => server.handle_search(req).await,
        AxonRequest::Research(req) => server.handle_research(req).await,
        _ => panic!("unexpected action {action}"),
    };
    response.expect(action).data
}

/// The only result is a private address, which indexing always rejects: a
/// rejection proves that indexing ran without queueing a job.
#[tokio::test]
async fn search_indexes_results_only_when_auto_source_is_true() {
    let results = json!([{"url": "http://10.0.0.1/page", "title": "t", "content": "c"}]);
    for extra in [json!({}), json!({ "auto_source": false })] {
        let data = call("search", extra, results.clone()).await["inline"].clone();
        assert_eq!(data["results"].as_array().unwrap().len(), 1, "{data}");
        assert_eq!(data["source_index_status"], "not_queued", "{data}");
        assert_eq!(data["source_jobs"], json!([]));
        assert_eq!(data["source_jobs_rejected"], json!([]));
    }

    let data = call("search", json!({ "auto_source": true }), results).await["inline"].clone();
    assert_eq!(data["source_jobs_rejected"][0]["kind"], "invalid_url");
}

/// With no results there is no LLM call. Indexing then reports `no_results`,
/// which proves that it ran.
#[tokio::test]
async fn research_indexes_results_only_when_auto_source_is_true() {
    for (extra, status) in [
        (json!({}), "not_queued"),
        (json!({ "auto_source": false }), "not_queued"),
        (json!({ "auto_source": true }), "no_results"),
    ] {
        let data = call("research", extra, json!([])).await;
        assert_eq!(data["shape"]["source_index_status"], status, "{data}");
    }
}
