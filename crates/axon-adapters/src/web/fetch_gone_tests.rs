use super::*;
use crate::boundary::FakeAdapterProviders;
use crate::boundary::RenderProvider;
use std::sync::atomic::{AtomicUsize, Ordering};

struct GoneRender {
    status: u16,
    calls: AtomicUsize,
}

#[async_trait::async_trait]
impl RenderProvider for GoneRender {
    async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let mut result = RenderProvider::render(&FakeAdapterProviders::new(), request).await?;
        result.markdown = "Missing page".into();
        result
            .metadata
            .insert("web_status".into(), serde_json::json!(self.status));
        Ok(result)
    }
    async fn capabilities(&self) -> Result<ProviderCapability> {
        RenderProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

#[tokio::test]
async fn missing_rendered_page_skips_chrome_fallback_and_error_content() {
    for status in [404, 410] {
        let provider = GoneRender {
            status,
            calls: AtomicUsize::new(0),
        };
        let item = missing_item();
        let acquired = super::super::render::acquire_via_auto_switch(
            &provider,
            &item,
            200,
            None,
            MetadataMap::new(),
            vec![],
        )
        .await
        .unwrap()
        .item
        .unwrap();
        assert!(
            matches!(acquired.content_ref, ContentRef::InlineText { ref text } if text.is_empty())
        );
        assert_eq!(provider.calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            acquired.metadata.get("web_status"),
            Some(&serde_json::json!(status))
        );
    }
}

struct GoneFetch(u16);
#[async_trait::async_trait]
impl FetchProvider for GoneFetch {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchedResource> {
        let mut fetched = FakeAdapterProviders::new().with_fetch_text(
            "This error page must never replace indexed documentation or become searchable content."
        ).fetch(request).await?;
        fetched.status = self.0;
        Ok(fetched)
    }
    async fn capabilities(&self) -> Result<ProviderCapability> {
        FetchProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

#[tokio::test]
async fn missing_http_page_cannot_index_the_error_response_body() {
    let item = missing_item();
    for status in [404, 410] {
        let acquired = acquire_via_fetch(
            &GoneFetch(status),
            &item,
            CachePolicy::Bypass,
            &[],
            &mut Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            matches!(acquired.content_ref, ContentRef::InlineText { ref text } if text.is_empty()),
            "confirmed missing pages must carry no body into normalization/preparation"
        );
        assert_eq!(
            acquired.metadata.get("web_status").and_then(Value::as_u64),
            Some(status.into())
        );
    }
}

#[tokio::test]
async fn blocked_http_page_is_an_error_not_a_document() {
    let item = missing_item();
    for status in [400, 401, 403] {
        let error = acquire_via_fetch(
            &GoneFetch(status),
            &item,
            CachePolicy::Bypass,
            &[],
            &mut Vec::new(),
        )
        .await
        .expect_err("an error page must not become a document");
        assert_eq!(error.code.to_string(), "web.fetch.error_status");
        assert!(error.message.contains(&status.to_string()), "{error}");
        assert!(!error.retryable);
    }
}

/// The real provider fails these statuses itself, under its own codes.
#[tokio::test]
async fn provider_status_failures_share_the_error_status_code() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = httpmock::MockServer::start_async().await;
    let provider = crate::providers::http_fetch::HttpFetchProvider::new(Default::default());
    for status in [429, 503] {
        let path = format!("/{status}");
        server
            .mock_async(|when, then| {
                when.path(&path);
                then.status(status);
            })
            .await;
        let mut item = missing_item();
        item.canonical_uri = server.url(&path);
        let error = acquire_via_fetch(&provider, &item, CachePolicy::Bypass, &[], &mut Vec::new())
            .await
            .expect_err("the origin refused the page");
        assert_eq!(error.code.to_string(), "web.fetch.error_status");
        assert_eq!(error.details["status"], status.to_string());
        assert!(error.retryable, "HTTP {status} can pass");
    }
}

fn missing_item() -> ManifestItem {
    ManifestItem {
        source_id: SourceId::new("source"),
        source_item_key: SourceItemKey::new("gone"),
        canonical_uri: "https://example.test/docs/gone".into(),
        item_kind: ItemKind::WebPage,
        content_kind: Some(ContentKind::Markdown),
        display_path: None,
        parent_key: None,
        size_bytes: None,
        content_hash: None,
        mtime: None,
        version: None,
        fetch_plan: None,
        metadata: MetadataMap::new(),
        graph_hints: vec![],
    }
}
