use super::*;
use crate::schema::{AxonRequest, parse_axon_request};
use axon_core::http::LoopbackGuard;
use axon_services::context::ServiceContext;
use httpmock::MockServer;
use std::sync::Arc;
use tokio::sync::OnceCell;

/// Parse and run a `search` call against a mock SearXNG. Its only result is a
/// private address, which indexing always rejects: a rejection proves that
/// indexing ran without queueing a job.
async fn call_search(extra: serde_json::Value) -> serde_json::Value {
    let _loopback = LoopbackGuard::allow();
    let searxng = MockServer::start_async().await;
    searxng
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(serde_json::json!({
                "results": [{"url": "http://10.0.0.1/page", "title": "t", "content": "c"}]
            }));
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

    let mut raw = serde_json::json!({
        "action": "search", "query": "q", "response_mode": "inline"
    });
    raw.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let AxonRequest::Search(req) =
        parse_axon_request(raw.as_object().unwrap().clone()).expect("search should parse")
    else {
        panic!("expected a search request");
    };
    let response = server.handle_search(req).await.expect("search");
    response.data["inline"].clone()
}

#[tokio::test]
async fn search_indexes_results_only_when_auto_source_is_true() {
    for extra in [
        serde_json::json!({}),
        serde_json::json!({ "auto_source": false }),
    ] {
        let data = call_search(extra).await;
        assert_eq!(data["results"].as_array().unwrap().len(), 1, "{data}");
        assert_eq!(data["source_index_status"], "not_queued", "{data}");
        assert_eq!(data["source_jobs"], serde_json::json!([]));
        assert_eq!(data["source_jobs_rejected"], serde_json::json!([]));
    }

    let data = call_search(serde_json::json!({ "auto_source": true })).await;
    assert_eq!(data["source_jobs_rejected"][0]["kind"], "invalid_url");
}
