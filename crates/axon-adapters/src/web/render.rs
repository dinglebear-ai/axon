//! Render-backed web acquisition helpers.

use axon_api::source::*;
use axon_core::logging::log_warn;

use crate::adapter::Result;
use crate::boundary::RenderProvider;

use super::acquire::AcquiredItem;
use super::binary::{binary_payload_error, reject_binary_rendered_payload};
use super::fetch::{page_error, reject_error_status};
use crate::web_engine::engine::url_utils::{redact_urls, sanitize_url_for_reporting};

pub(super) async fn acquire_via_auto_switch(
    render: &dyn RenderProvider,
    item: &ManifestItem,
    min_markdown_chars: usize,
    automation_script: Option<ArtifactRef>,
    render_metadata: MetadataMap,
    mut warnings: Vec<SourceWarning>,
) -> Result<AcquiredItem> {
    let first = render
        .render(build_render_request(
            item,
            RenderMode::Http,
            automation_script.clone(),
            render_metadata.clone(),
        ))
        .await
        .map_err(|error| page_error(item, error))?;
    if rendered_is_missing(&first)
        || rendered_from_binary(&first)
        || (first.markdown.chars().count() >= min_markdown_chars
            && !says_it_is_loading(&first.markdown))
    {
        return Ok(AcquiredItem {
            item: Some(acquired_from_rendered(item, first, "auto_switch_http")?),
            warnings,
        });
    }
    match render
        .render(build_render_request(
            item,
            RenderMode::Chrome,
            automation_script,
            render_metadata,
        ))
        .await
    {
        Ok(rendered) => {
            let keep_http = http_is_better(&first, &rendered, min_markdown_chars);
            if keep_http || content_chars(&rendered) < content_chars(&first) {
                warnings.push(comparison_warning(item, &first, &rendered, keep_http));
            }
            let (chosen, method_tag) = if keep_http {
                (first, "auto_switch_http_fallback")
            } else {
                (rendered, "auto_switch_chrome")
            };
            Ok(AcquiredItem {
                item: Some(acquired_from_rendered(item, chosen, method_tag)?),
                warnings,
            })
        }
        // There is no HTTP content to fall back to, so the Chrome cause wins.
        Err(err) if content_chars(&first) == 0 => Err(page_error(item, err)),
        Err(err) => {
            let report_uri = sanitize_url_for_reporting(&item.canonical_uri);
            let cause = redact_urls(&err.message);
            log_warn(&format!(
                "auto_switch: chrome re-render failed for {report_uri} — keeping HTTP result: {}: {cause}",
                err.code
            ));
            warnings.push(SourceWarning {
                code: "web.auto_switch.chrome_fallback_failed".to_string(),
                severity: Severity::Warning,
                message: format!(
                    "chrome re-render failed for {report_uri} — kept HTTP result: {}: {cause}",
                    err.code
                ),
                source_item_key: Some(item.source_item_key.clone()),
                retryable: err.retryable,
            });
            Ok(AcquiredItem {
                item: Some(acquired_from_rendered(
                    item,
                    first,
                    "auto_switch_http_fallback",
                )?),
                warnings,
            })
        }
    }
}

pub(super) fn build_render_request(
    item: &ManifestItem,
    mode: RenderMode,
    automation_script: Option<ArtifactRef>,
    mut metadata: MetadataMap,
) -> RenderRequest {
    copy_provider_execution_metadata(&item.metadata, &mut metadata);
    RenderRequest {
        uri: item.canonical_uri.clone(),
        mode,
        timeout_ms: None,
        wait_ms: None,
        automation_script,
        credential_refs: Vec::new(),
        metadata,
    }
}

pub(super) fn acquired_from_rendered(
    item: &ManifestItem,
    mut rendered: RenderedResource,
    method_tag: &'static str,
) -> Result<AcquiredSourceItem> {
    let mut html = None;
    if rendered_is_missing(&rendered) {
        rendered.markdown.clear();
        rendered.html = None;
        rendered.text = None;
        rendered.metadata.remove("web_title");
        tracing::info!(source_id = %item.source_id.0, source_item_key = %item.source_item_key.0,
            "confirmed missing rendered page; excluding response body from indexing");
    } else {
        reject_error_status(item, rendered_status(&rendered).unwrap_or(200))?;
        if rendered_from_binary(&rendered) {
            return Err(binary_payload_error(item));
        }
        html = requested_html(&mut rendered).filter(|html| !html.trim().is_empty());
        if html.is_none() {
            reject_empty_render(item, &rendered)?;
        }
    }
    reject_binary_rendered_payload(item, &rendered.markdown)?;
    let mut manifest_item = item.clone();
    if let Some(html) = html {
        rendered.markdown = html;
        manifest_item.content_kind = Some(ContentKind::Html);
    } else {
        manifest_item.content_kind = Some(ContentKind::Markdown);
    }
    manifest_item.content_hash = Some(super::manifest_items::content_ref_hash(
        &ContentRef::InlineText {
            text: rendered.markdown.clone(),
        },
    ));
    manifest_item.version = None;

    let mut metadata = MetadataMap::new();
    if let Some(status) = rendered_status(&rendered) {
        metadata.insert("web_status".into(), serde_json::json!(status));
    }
    if let Some(title) = rendered
        .metadata
        .get("web_title")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            rendered
                .html
                .as_deref()
                .and_then(super::metadata::title_from_html)
        })
    {
        metadata.insert("web_title".to_string(), serde_json::json!(title));
    }
    metadata.insert(
        "web_fetch_method".to_string(),
        serde_json::json!(method_tag),
    );
    metadata.insert(
        "web_render_mode".to_string(),
        serde_json::json!(render_mode_tag(rendered.render_mode)),
    );

    Ok(AcquiredSourceItem {
        manifest_item,
        fetch_status: LifecycleStatus::Completed,
        content_ref: ContentRef::InlineText {
            text: rendered.markdown,
        },
        raw_artifact_id: None,
        headers: RedactedHeaders {
            headers: Vec::new(),
        },
        fetched_at: rendered.captured_at,
        metadata,
    })
}

/// The page's HTML when the caller asked for it instead of markdown.
fn requested_html(rendered: &mut RenderedResource) -> Option<String> {
    let format = rendered.metadata.get("format")?.as_str()?;
    matches!(format, "html" | "rawHtml")
        .then(|| rendered.html.take())
        .flatten()
}

/// Whether a line holds nothing but a loading message, as on pages whose
/// content arrives by script. Prose that only mentions loading doesn't match.
fn says_it_is_loading(markdown: &str) -> bool {
    markdown.lines().any(|line| {
        let line = line
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        matches!(
            line.as_str(),
            "loading" | "working" | "please wait" | "loading please wait"
        )
    })
}

fn rendered_is_missing(rendered: &RenderedResource) -> bool {
    matches!(rendered_status(rendered), Some(404 | 410))
}

fn rendered_status(rendered: &RenderedResource) -> Option<u64> {
    rendered
        .metadata
        .get("web_status")
        .and_then(serde_json::Value::as_u64)
}

/// Whether the origin sent a PDF, or a binary body that the renderer dropped.
fn rendered_from_binary(rendered: &RenderedResource) -> bool {
    let content_type = rendered
        .metadata
        .get("web_content_type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    super::pdf::is_pdf_type(content_type)
        || (content_chars(rendered) == 0 && content_type.starts_with("application/octet-stream"))
}

fn content_chars(rendered: &RenderedResource) -> usize {
    rendered.markdown.trim().chars().count()
}

/// Whether to keep the HTTP render. A Chrome 404/410 confirms that a thin page
/// is gone, but does not outweigh a full one. A finished page may be shorter
/// than the shell that said it was loading.
fn http_is_better(http: &RenderedResource, chrome: &RenderedResource, min_chars: usize) -> bool {
    if rendered_is_missing(chrome) {
        return rendered_status(http).unwrap_or(200) == 200
            && http.markdown.chars().count() >= min_chars;
    }
    let chrome_chars = content_chars(chrome);
    let finished_loading =
        says_it_is_loading(&http.markdown) && !says_it_is_loading(&chrome.markdown);
    chrome_chars < content_chars(http) && (chrome_chars == 0 || !finished_loading)
}

/// Says which render was kept when Chrome disagreed with HTTP.
fn comparison_warning(
    item: &ManifestItem,
    http: &RenderedResource,
    chrome: &RenderedResource,
    keep_http: bool,
) -> SourceWarning {
    let report_uri = sanitize_url_for_reporting(&item.canonical_uri);
    let status =
        rendered_status(chrome).map_or_else(String::new, |status| format!(" (HTTP {status})"));
    let (code, outcome) = match (keep_http, rendered_is_missing(chrome)) {
        (true, true) => (
            "chrome_missing",
            "says the page is missing; kept HTTP result",
        ),
        (true, false) => (
            "chrome_returned_less",
            "returned less content; kept HTTP result",
        ),
        (false, _) => (
            "chrome_shorter_used",
            "returned less content; used it anyway",
        ),
    };
    let message = format!(
        "chrome re-render of {report_uri}{status} {outcome}: {} vs {} characters",
        content_chars(chrome),
        content_chars(http)
    );
    log_warn(&format!("auto_switch: {message}"));
    SourceWarning {
        code: format!("web.auto_switch.{code}"),
        severity: Severity::Warning,
        message,
        source_item_key: Some(item.source_item_key.clone()),
        retryable: false,
    }
}

fn reject_empty_render(item: &ManifestItem, rendered: &RenderedResource) -> Result<()> {
    if content_chars(rendered) > 0 {
        return Ok(());
    }
    let report_uri = sanitize_url_for_reporting(&item.canonical_uri);
    Err(ApiError::new(
        "web.render.empty",
        ErrorStage::Rendering,
        format!(
            "{} render of {report_uri} returned no content",
            render_mode_tag(rendered.render_mode)
        ),
    )
    .with_source_id(item.source_id.0.clone())
    .with_context("uri", report_uri))
}

fn render_mode_tag(mode: RenderMode) -> &'static str {
    match mode {
        RenderMode::Http => "http",
        RenderMode::Chrome => "chrome",
        RenderMode::AutoSwitch => "auto_switch",
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
