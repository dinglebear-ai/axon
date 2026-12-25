use super::*;
use crate::boundary::FakeAdapterProviders;

/// Renders fixed markdown per mode, or fails when `None`.
struct ScriptedRender {
    http: &'static str,
    chrome: Option<&'static str>,
}

#[async_trait::async_trait]
impl RenderProvider for ScriptedRender {
    async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
        let scripted = match request.mode {
            RenderMode::Http => Some(self.http),
            _ => self.chrome,
        };
        let markdown = scripted.ok_or_else(|| {
            ApiError::new(
                "render.transient",
                ErrorStage::Rendering,
                "chrome unreachable at https://example.com/docs?token=secret",
            )
        })?;
        let mut rendered = RenderProvider::render(&FakeAdapterProviders::new(), request).await?;
        rendered.markdown = markdown.into();
        rendered
            .metadata
            .insert("web_status".into(), serde_json::json!(200));
        Ok(rendered)
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        RenderProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

fn item() -> ManifestItem {
    ManifestItem {
        source_id: SourceId::new("source"),
        source_item_key: SourceItemKey::new("docs"),
        canonical_uri: "https://example.com/docs?token=secret".into(),
        item_kind: ItemKind::WebPage,
        content_kind: None,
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

async fn auto_switch(http: &'static str, chrome: Option<&'static str>) -> Result<AcquiredItem> {
    acquire_via_auto_switch(
        &ScriptedRender { http, chrome },
        &item(),
        20,
        None,
        MetadataMap::new(),
        vec![],
    )
    .await
}

fn text(acquired: &AcquiredItem) -> &str {
    match &acquired.item.as_ref().expect("item").content_ref {
        ContentRef::InlineText { text } => text,
        other => panic!("unexpected content {other:?}"),
    }
}

#[tokio::test]
async fn auto_switch_keeps_the_http_result_when_chrome_returns_less() {
    for chrome in ["", "short"] {
        let acquired = auto_switch("thin http page", Some(chrome))
            .await
            .expect("the HTTP result is still usable");
        assert_eq!(text(&acquired), "thin http page");
        assert_eq!(
            acquired.warnings[0].code,
            "web.auto_switch.chrome_returned_less"
        );
        assert!(!acquired.warnings[0].message.contains("secret"));
    }
}

#[tokio::test]
async fn auto_switch_accepts_a_longer_or_thin_chrome_result_without_warning() {
    for chrome in ["a longer page rendered by chrome", "thin chrome pg"] {
        let acquired = auto_switch("thin http page", Some(chrome))
            .await
            .expect("chrome result");
        assert_eq!(text(&acquired), chrome);
        assert!(acquired.warnings.is_empty());
    }
}

#[tokio::test]
async fn empty_successful_render_is_an_error() {
    let error = auto_switch("", Some(" \n"))
        .await
        .expect_err("nothing was rendered");
    assert_eq!(error.code.to_string(), "web.render.empty");
}

#[tokio::test]
async fn empty_http_render_reports_why_chrome_could_not_help() {
    let error = auto_switch("", None)
        .await
        .expect_err("neither mode produced content");
    assert_eq!(error.code.to_string(), "render.transient");
    assert!(error.message.contains("chrome unreachable"), "{error}");
    assert!(!error.message.contains("secret"), "{error}");
}

#[tokio::test]
async fn chrome_failure_warning_keeps_the_cause_and_redacts_the_url() {
    let acquired = auto_switch("thin http page", None)
        .await
        .expect("HTTP fallback");
    let message = &acquired.warnings[0].message;
    assert!(message.contains("chrome unreachable"), "{message}");
    assert!(!message.contains("secret"), "{message}");
}
