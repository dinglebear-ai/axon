//! Render mode projections at the provider boundary.
use axon_api::source::{MetadataMap, RenderMode};
use axon_core::config::RenderMode as CoreRenderMode;

pub(crate) fn map_render_mode(mode: RenderMode) -> CoreRenderMode {
    match mode {
        RenderMode::Http => CoreRenderMode::Http,
        RenderMode::Chrome => CoreRenderMode::Chrome,
        RenderMode::AutoSwitch => CoreRenderMode::AutoSwitch,
    }
}

pub(crate) fn map_core_render_mode(mode: CoreRenderMode) -> RenderMode {
    match mode {
        CoreRenderMode::Http => RenderMode::Http,
        CoreRenderMode::Chrome => RenderMode::Chrome,
        CoreRenderMode::AutoSwitch => RenderMode::AutoSwitch,
    }
}

/// Request headers in the `Name: value` form `Config::custom_headers` takes.
pub(super) fn header_lines(metadata: &MetadataMap) -> Vec<String> {
    metadata
        .get("headers")
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| value.as_str().map(|value| format!("{name}: {value}")))
        .collect()
}
