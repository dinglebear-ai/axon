use super::*;
use crate::boundary::FakeAdapterProviders;

/// Renders fixed markdown per mode, or fails when `None`.
struct ScriptedRender {
    http: &'static str,
    chrome: Option<&'static str>,
    chrome_status: u64,
}

#[async_trait::async_trait]
impl RenderProvider for ScriptedRender {
    async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
        let scripted = match request.mode {
            RenderMode::Http => Some(self.http),
            _ => self.chrome,
        };
        let status = match request.mode {
            RenderMode::Http => 200,
            _ => self.chrome_status,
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
            .insert("web_status".into(), serde_json::json!(status));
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
    auto_switch_with_status(http, chrome, 200).await
}

async fn auto_switch_with_status(
    http: &'static str,
    chrome: Option<&'static str>,
    chrome_status: u64,
) -> Result<AcquiredItem> {
    acquire_via_auto_switch(
        &ScriptedRender {
            http,
            chrome,
            chrome_status,
        },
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
async fn auto_switch_tries_chrome_when_the_page_says_it_is_loading() {
    for shell in [
        "Portal title\nWorking...\n# Procurement Portal\n* Open Public Opportunities",
        "A menu that is long enough on its own\n**Loading\u{2026}**",
        "Please wait\nA footer that is long enough on its own",
    ] {
        // A finished page counts even when it is shorter than the loading one.
        for page in [
            "Portal title\n| Bid 12 | Roof repair | Closes January 9 | and more rows |",
            "Bid 12",
        ] {
            let acquired = auto_switch(shell, Some(page)).await.expect("chrome result");
            assert_eq!(text(&acquired), page, "{shell}");
            let shorter = page.len() < shell.len();
            assert_eq!(acquired.warnings.len(), usize::from(shorter), "{shell}");
            if shorter {
                assert_eq!(
                    acquired.warnings[0].code,
                    "web.auto_switch.chrome_shorter_used"
                );
            }
        }
    }
}

#[tokio::test]
async fn auto_switch_keeps_the_http_result_when_chrome_is_still_loading() {
    let page = "Loading\nBid 12, roof repair, closes January 9";
    let acquired = auto_switch(page, Some("Loading..."))
        .await
        .expect("http result");
    assert_eq!(text(&acquired), page);
    assert_eq!(
        acquired.warnings[0].code,
        "web.auto_switch.chrome_returned_less"
    );
}

#[tokio::test]
async fn auto_switch_believes_a_missing_page_only_over_a_thin_one() {
    let page = "Loading\nBid 12, roof repair, closes January 9";
    for status in [404, 410] {
        let kept = auto_switch_with_status(page, Some("Not found"), status)
            .await
            .expect("http result");
        assert_eq!(text(&kept), page);
        assert_eq!(kept.warnings[0].code, "web.auto_switch.chrome_missing");
        assert!(!kept.warnings[0].message.contains("secret"));

        let removed = auto_switch_with_status("thin http page", Some("Not found"), status)
            .await
            .expect("confirmed removal");
        assert_eq!(text(&removed), "");
    }
}

#[tokio::test]
async fn auto_switch_keeps_pages_that_only_mention_loading() {
    let article = "Loading dock repairs start Monday\nCrews are working on Main Street";
    let acquired = auto_switch(article, None).await.expect("http result");
    assert_eq!(text(&acquired), article);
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

#[tokio::test]
async fn html_format_returns_the_rendered_html() {
    let table = "<table><tr><td>Bid 12</td></tr></table>";
    for (format, markdown, kind, expected) in [
        ("rawHtml", "Bid 12", ContentKind::Html, table),
        // A selector that matches nothing empties the markdown, not the HTML.
        ("rawHtml", "", ContentKind::Html, table),
        ("markdown", "Bid 12", ContentKind::Markdown, "Bid 12"),
    ] {
        let mut metadata = MetadataMap::new();
        metadata.insert("format".into(), serde_json::json!(format));
        let request = build_render_request(&item(), RenderMode::Chrome, None, metadata);
        let mut rendered = RenderProvider::render(&FakeAdapterProviders::new(), request)
            .await
            .expect("rendered");
        rendered.markdown = markdown.into();
        rendered.html = Some(table.into());
        let acquired = acquired_from_rendered(&item(), rendered, "chrome").expect("acquired");
        assert_eq!(acquired.manifest_item.content_kind, Some(kind));
        let ContentRef::InlineText { text } = acquired.content_ref else {
            panic!("inline text expected");
        };
        assert_eq!(text, expected);
    }
}
