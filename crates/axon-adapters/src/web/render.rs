//! Render-backed web acquisition helpers.

use axon_api::source::*;
use axon_core::logging::log_warn;

use crate::adapter::Result;
use crate::boundary::RenderProvider;

use super::acquire::{AcquiredItem, sanitize_provider_error};
use super::binary::reject_binary_rendered_payload;
use super::fetch::{is_error_status, reject_error_status};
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
        .map_err(|error| sanitize_provider_error(error, &item.canonical_uri))?;
    let first_blocked = is_error_status(rendered_status(&first).unwrap_or(200));
    if rendered_is_missing(&first)
        || (!first_blocked && first.markdown.chars().count() >= min_markdown_chars)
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
        Ok(rendered) if !first_blocked && chrome_returned_less(&first, &rendered) => {
            let report_uri = sanitize_url_for_reporting(&item.canonical_uri);
            let status = rendered_status(&rendered)
                .map_or_else(String::new, |status| format!(" (HTTP {status})"));
            let message = format!(
                "chrome re-render of {report_uri} returned less content than HTTP{status}: {} vs {} characters; kept HTTP result",
                content_chars(&rendered),
                content_chars(&first)
            );
            log_warn(&format!("auto_switch: {message}"));
            warnings.push(SourceWarning {
                code: "web.auto_switch.chrome_returned_less".to_string(),
                severity: Severity::Warning,
                message,
                source_item_key: Some(item.source_item_key.clone()),
                retryable: false,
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
        Ok(rendered) => Ok(AcquiredItem {
            item: Some(acquired_from_rendered(
                item,
                rendered,
                "auto_switch_chrome",
            )?),
            warnings,
        }),
        // There is no HTTP content to fall back to, so the Chrome cause wins.
        Err(err) if !first_blocked && content_chars(&first) == 0 => {
            Err(sanitize_provider_error(err, &item.canonical_uri))
        }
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
    if rendered_is_missing(&rendered) {
        rendered.markdown.clear();
        rendered.html = None;
        rendered.text = None;
        rendered.metadata.remove("web_title");
        tracing::info!(source_id = %item.source_id.0, source_item_key = %item.source_item_key.0,
            "confirmed missing rendered page; excluding response body from indexing");
    } else {
        reject_error_status(item, rendered_status(&rendered).unwrap_or(200))?;
        reject_empty_render(item, &rendered)?;
    }
    reject_binary_rendered_payload(item, &rendered.markdown)?;
    let mut manifest_item = item.clone();
    manifest_item.content_kind = Some(ContentKind::Markdown);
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

fn rendered_is_missing(rendered: &RenderedResource) -> bool {
    matches!(rendered_status(rendered), Some(404 | 410))
}

fn rendered_status(rendered: &RenderedResource) -> Option<u64> {
    rendered
        .metadata
        .get("web_status")
        .and_then(serde_json::Value::as_u64)
}

fn content_chars(rendered: &RenderedResource) -> usize {
    rendered.markdown.trim().chars().count()
}

/// Whether the HTTP render is the better result. A Chrome 404/410 is still
/// accepted, because it confirms the page is gone.
fn chrome_returned_less(http: &RenderedResource, chrome: &RenderedResource) -> bool {
    let http_chars = content_chars(http);
    http_chars > 0
        && !rendered_is_missing(chrome)
        && (is_error_status(rendered_status(chrome).unwrap_or(200))
            || content_chars(chrome) < http_chars)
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
