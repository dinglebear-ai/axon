use super::map_scrape_payload;
use super::{
    redact_sensitive_structured_keys, run_with_scrape_batch_timeout, scrape, scrape_batch,
    validate_and_normalize_scrape_url,
};
use crate::events::{LogLevel, ServiceEvent};
use axon_core::config::Config;
use std::time::Duration;
use tokio::sync::mpsc;

#[test]
fn map_scrape_payload_initializes_without_artifact_handle() {
    let result = map_scrape_payload(serde_json::json!({
        "url": "https://example.com",
        "markdown": "# Example"
    }))
    .expect("scrape payload");

    assert_eq!(result.url, "https://example.com");
    assert!(result.artifact_handle.is_none());
}

#[test]
fn structured_summary_redaction_uses_semantic_secret_keys() {
    let value = serde_json::json!({
        "token_count": 4096,
        "password_policy": "required",
        "authorizationStatus": "required",
        "accessToken": "must-not-survive",
        "cookie": "session=must-not-survive",
        "nested": {"clientSecret": "must-not-survive", "tokenizer": "qwen"}
    });

    let redacted = redact_sensitive_structured_keys(value);
    assert_eq!(redacted["token_count"], 4096);
    assert_eq!(redacted["password_policy"], "required");
    assert_eq!(redacted["authorizationStatus"], "required");
    assert_eq!(redacted["nested"]["tokenizer"], "qwen");
    assert!(redacted.get("accessToken").is_none());
    assert!(redacted.get("cookie").is_none());
    assert!(redacted["nested"].get("clientSecret").is_none());
}

#[tokio::test]
async fn scrape_rejects_private_ip_before_fetch() {
    let err = scrape(&Config::default(), "http://127.0.0.1/admin", None)
        .await
        .expect_err("private URL should be rejected");

    assert!(
        err.to_string().contains("invalid scrape url"),
        "error should identify scrape URL validation, got: {err}"
    );
    assert!(
        err.to_string().contains("blocked"),
        "error should preserve SSRF blocker reason, got: {err}"
    );
}

#[tokio::test]
async fn scrape_batch_rejects_more_than_fifty_urls_before_fetch() {
    let urls = (0..51)
        .map(|idx| format!("https://example.com/{idx}"))
        .collect::<Vec<_>>();

    let err = scrape_batch(&Config::default(), &urls, None)
        .await
        .expect_err("batch should reject over-cap input");

    assert!(
        err.to_string().contains("at most 50 urls"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn scrape_batch_timeout_error_is_deterministic() {
    let err = run_with_scrape_batch_timeout(Duration::from_secs(1), async {
        std::future::pending::<Result<Vec<crate::types::ScrapeResult>, super::ScrapeBatchError>>()
            .await
    })
    .await
    .expect_err("pending batch should time out");

    assert_eq!(err.to_string(), "scrape batch timed out after 1s");
}

#[tokio::test]
async fn scrape_emits_start_log_event_during_validation() {
    let (tx, mut rx) = mpsc::channel(4);

    let _ = validate_and_normalize_scrape_url("http://127.0.0.1/admin", &Some(tx)).await;

    let event = rx.recv().await.expect("start event");
    assert_eq!(
        event,
        ServiceEvent::Log {
            level: LogLevel::Info,
            message: "scrape starting: http://127.0.0.1/admin".to_string(),
        }
    );
}

#[test]
fn scrape_result_reports_only_a_known_status_and_any_warnings() {
    let document = |status: Option<u16>| {
        let mut metadata = axon_api::source::MetadataMap::new();
        if let Some(status) = status {
            metadata.insert("web_status".to_string(), serde_json::json!(status));
        }
        axon_api::source::SourceDocument {
            document_id: "doc".into(),
            source_id: "source".into(),
            source_item_key: "item".into(),
            canonical_uri: "https://example.com/".to_string(),
            content_kind: axon_api::source::ContentKind::Markdown,
            content: axon_api::source::ContentRef::InlineText {
                text: "# Example".to_string(),
            },
            metadata,
            title: None,
            language: None,
            path: None,
            mime_type: None,
            structured_payload: None,
            artifact_id: None,
            chunk_hints: Vec::new(),
            parser_hints: Vec::new(),
        }
    };
    let status = |status| {
        super::scrape_result_from_document(&Config::default(), document(status))
            .expect("scrape result")
            .payload["status_code"]
            .clone()
    };

    let mut partial = document(Some(200));
    let warnings = serde_json::json!([{"code": "web.pdf.pages_without_text", "message": "2"}]);
    partial
        .metadata
        .insert("web_warnings".to_string(), warnings.clone());
    let result = super::scrape_result_from_document(&Config::default(), partial).unwrap();
    assert_eq!(result.payload["warnings"], warnings);

    assert_eq!(status(None), serde_json::Value::Null);
    assert_eq!(status(Some(404)), 404);
}
