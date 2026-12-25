use super::*;

fn auth_ctx(scopes: &[&str]) -> AuthContext {
    AuthContext {
        sub: "tester".to_string(),
        actor_key: None,
        scopes: scopes.iter().map(|s| s.to_string()).collect(),
        issuer: "test".to_string(),
        via_session: false,
        csrf_token: None,
        email: None,
    }
}

/// `require_mutates_if_write_scope` exists specifically so `/v1/search` and
/// `/v1/research` — nominally `axon:read` routes that can enqueue
/// Source jobs — cannot be reached by a read-only caller. This pins the
/// CWE-863 fix: an `axon:read`-only caller must be rejected even though
/// `axon_authz::scope_satisfies(["axon:read"], "axon:write")` returns `true`
/// (the deliberate broad-scope compatibility widening documented on
/// `has_explicit_scope`). If this regresses back to `scope_satisfies`, this
/// test fails.
#[test]
fn read_only_caller_is_rejected_by_mutates_if_elevation() {
    assert!(axon_authz::scope_satisfies(
        &["axon:read".to_string()],
        "axon:write"
    ));

    let ext = Extension(auth_ctx(&["axon:read"]));
    let result = require_mutates_if_write_scope(Some(&ext));
    assert!(
        result.is_err(),
        "axon:read-only caller must not pass the axon:write elevation check"
    );
}

#[test]
fn explicit_write_scope_caller_passes_mutates_if_elevation() {
    let ext = Extension(auth_ctx(&["axon:write"]));
    assert!(require_mutates_if_write_scope(Some(&ext)).is_ok());
}

#[test]
fn full_access_scope_caller_passes_mutates_if_elevation() {
    // AXON_FULL_ACCESS_SCOPE ("axon:read axon:write") is issued to fully
    // authorized OAuth users and holds axon:write explicitly, so it must
    // still pass the strict elevation check.
    let ext = Extension(auth_ctx(&["axon:read axon:write"]));
    assert!(require_mutates_if_write_scope(Some(&ext)).is_ok());
}

#[test]
fn loopback_dev_with_no_auth_context_is_allowed() {
    assert!(require_mutates_if_write_scope(None).is_ok());
}

/// The mock SearXNG's only result is a private address, which indexing always
/// rejects: a rejection proves that indexing ran without queueing a job.
#[tokio::test]
#[serial_test::serial]
async fn search_indexes_results_only_when_auto_source_is_true() {
    use crate::server::test_support::{EnvGuard, spawn_full_test_server_with_config, stop};
    use axon_authz::http::AuthPolicy;

    let _env = EnvGuard::set(None);
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let searxng = httpmock::MockServer::start_async().await;
    searxng
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(json!({
                "results": [{"url": "http://10.0.0.1/page", "title": "t", "content": "c"}]
            }));
        })
        .await;
    let cfg = Config {
        searxng_url: searxng.base_url(),
        ..Config::default()
    };
    let (base, shutdown, handle) =
        spawn_full_test_server_with_config(AuthPolicy::LoopbackDev, cfg).await;
    let client = reqwest::Client::new();
    let search = async |body: serde_json::Value| -> serde_json::Value {
        let response = client
            .post(format!("{base}/v1/search"))
            .json(&body)
            .send()
            .await
            .expect("search request");
        assert_eq!(response.status(), StatusCode::OK, "{body}");
        response.json().await.expect("search response")
    };

    for body in [
        json!({ "query": "q" }),
        json!({ "query": "q", "auto_source": false }),
    ] {
        let data = search(body).await;
        assert_eq!(data["results"].as_array().unwrap().len(), 1, "{data}");
        assert_eq!(data["source_index_status"], "not_queued", "{data}");
        assert_eq!(data["source_jobs"], json!([]));
        assert_eq!(data["source_jobs_rejected"], json!([]));
    }

    let data = search(json!({ "query": "q", "auto_source": true })).await;
    assert_eq!(data["source_jobs_rejected"][0]["kind"], "invalid_url");

    stop(shutdown, handle).await;
}

/// The mock SearXNG has no results, so no LLM call is made. Indexing then
/// reports `no_results`, which proves that it ran.
async fn assert_research_indexes_only_with_auto_source(route: &str) {
    use crate::server::test_support::{EnvGuard, spawn_full_test_server_with_config, stop};
    use axon_authz::http::AuthPolicy;

    let _env = EnvGuard::set(None);
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let searxng = httpmock::MockServer::start_async().await;
    searxng
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(json!({ "results": [] }));
        })
        .await;
    let cfg = Config {
        searxng_url: searxng.base_url(),
        ..Config::default()
    };
    let (base, shutdown, handle) =
        spawn_full_test_server_with_config(AuthPolicy::LoopbackDev, cfg).await;
    let client = reqwest::Client::new();

    for (body, status) in [
        (json!({ "query": "q" }), "not_queued"),
        (json!({ "query": "q", "auto_source": false }), "not_queued"),
        (json!({ "query": "q", "auto_source": true }), "no_results"),
    ] {
        let response = client
            .post(format!("{base}{route}"))
            .json(&body)
            .send()
            .await
            .expect("research request");
        assert_eq!(response.status(), StatusCode::OK, "{body}");
        let text = response.text().await.expect("research response");
        assert!(
            text.contains(&format!("\"source_index_status\":\"{status}\"")),
            "{body}: {text}"
        );
    }

    stop(shutdown, handle).await;
}

#[tokio::test]
#[serial_test::serial]
async fn research_indexes_results_only_when_auto_source_is_true() {
    assert_research_indexes_only_with_auto_source("/v1/research").await;
}

#[tokio::test]
#[serial_test::serial]
async fn research_stream_indexes_results_only_when_auto_source_is_true() {
    assert_research_indexes_only_with_auto_source("/v1/research/stream").await;
}
