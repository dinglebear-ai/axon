use super::*;
use axon_core::config::CommandKind;
use axon_services::types::ServiceTimeRange;

fn make_search_cfg(key: &str, query: &str) -> Config {
    let mut cfg = Config::test_default();
    cfg.command = CommandKind::Search;
    cfg.positional = vec![query.to_string()];
    cfg.tavily_api_key = key.to_string();
    cfg
}

#[test]
fn search_cfg_time_range_defaults_to_none() {
    let cfg = make_search_cfg("tvly-key", "rust async");
    assert!(
        cfg.search_time_range.is_none(),
        "search_time_range should default to None"
    );
}

#[test]
fn parse_search_time_range_supports_known_values() {
    assert!(matches!(
        parse_service_time_range(Some("day")),
        Some(ServiceTimeRange::Day)
    ));
    assert!(matches!(
        parse_service_time_range(Some("week")),
        Some(ServiceTimeRange::Week)
    ));
    assert!(matches!(
        parse_service_time_range(Some("month")),
        Some(ServiceTimeRange::Month)
    ));
    assert!(matches!(
        parse_service_time_range(Some("year")),
        Some(ServiceTimeRange::Year)
    ));
}

#[test]
fn parse_search_time_range_rejects_unknown_values() {
    assert!(parse_service_time_range(Some("decade")).is_none());
    assert!(parse_service_time_range(Some("")).is_none());
    assert!(parse_service_time_range(None).is_none());
}

#[tokio::test]
async fn run_search_rejects_empty_tavily_key() {
    // run_search bails before touching service_context when the key is empty,
    // so any constructible context works here. Isolate the jobs DB so building
    // the context never opens a shared on-disk ~/.axon/jobs.db from another
    // checkout or runtime (which may hold a non-canonical schema).
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut cfg = make_search_cfg("", "rust async");
    cfg.sqlite_path = tmp.path().join("jobs.db");
    let ctx = ServiceContext::new(std::sync::Arc::new(cfg.clone()))
        .await
        .unwrap();
    let err = run_search(&cfg, &ctx).await.unwrap_err();
    assert!(
        err.to_string().contains("TAVILY_API_KEY"),
        "expected TAVILY_API_KEY error, got: {err}"
    );
}

#[test]
fn summarize_snippet_collapses_whitespace_and_truncates() {
    let snippet = format!("first\n\nsecond\t{}", "word ".repeat(80));
    let got = summarize_snippet(&snippet);

    assert!(!got.contains('\n'));
    assert!(!got.contains('\t'));
    assert!(got.chars().count() <= 117);
    assert!(got.ends_with('…'));
}

#[test]
fn summarize_snippet_keeps_short_text() {
    assert_eq!(summarize_snippet("short\nsnippet"), "short snippet");
}

/// The mock SearXNG's only result is a private address, which indexing always
/// rejects, so `--auto-source` reports that failure and queues nothing.
#[tokio::test]
async fn run_search_indexes_results_only_with_auto_source() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let searxng = httpmock::MockServer::start_async().await;
    searxng
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/search");
            then.status(200).json_body(serde_json::json!({
                "results": [{"url": "http://10.0.0.1/page", "title": "t", "content": "c"}]
            }));
        })
        .await;
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut cfg = make_search_cfg("", "rust async");
    cfg.searxng_url = searxng.base_url();
    cfg.sqlite_path = tmp.path().join("jobs.db");
    let ctx = ServiceContext::new(std::sync::Arc::new(cfg.clone()))
        .await
        .unwrap();

    run_search(&cfg, &ctx)
        .await
        .expect("a plain search must not depend on indexing");

    cfg.search_auto_source = true;
    let err = run_search(&cfg, &ctx).await.unwrap_err();
    assert!(
        err.to_string().contains("no result URLs were queued"),
        "got: {err}"
    );
}
