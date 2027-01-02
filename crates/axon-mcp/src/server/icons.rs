//! The pictures apps show for this server and its tools.
//!
//! They are links to the files in `assets/`, so a long tool list stays small.

use rmcp::model::{Icon, Tool};

const ASSETS: &str = "https://raw.githubusercontent.com/dinglebear-ai/axon/main/assets";

/// How a tool's name starts, and the picture for it. `jobs` covers `jobs_get`,
/// `jobs_cancel` and the rest.
const TOOL_ICONS: &[(&str, &str)] = &[
    ("axon_status_dashboard", "layout-dashboard"),
    ("artifacts", "shapes"),
    ("ask", "message-circle-question-mark"),
    ("brand", "palette"),
    ("capabilities", "list-checks"),
    ("chat", "message-circle"),
    ("code_search", "file-search"),
    ("codex", "square-terminal"),
    ("collections", "library-big"),
    ("crawl", "waypoints"),
    ("diff", "file-diff"),
    ("doctor", "stethoscope"),
    ("embed", "layers"),
    ("endpoints", "plug"),
    ("evaluate", "scale"),
    ("extract", "table-2"),
    ("graph", "chart-network"),
    ("help", "circle-question-mark"),
    ("ingest", "download"),
    ("jobs", "list-todo"),
    ("map", "map"),
    ("memory", "notebook-pen"),
    ("providers", "server-cog"),
    ("prune", "brush-cleaning"),
    ("query", "text-search"),
    ("research", "telescope"),
    ("reset", "rotate-ccw"),
    ("resolve", "signpost"),
    ("retrieve", "file-text"),
    ("scrape", "file-down"),
    ("screenshot", "camera"),
    ("search", "search"),
    ("source", "folder-input"),
    ("status", "activity"),
    ("suggest", "lightbulb"),
    ("summarize", "text-quote"),
    ("uploads", "upload"),
    ("watch", "eye"),
];

/// The server's logo. PNG comes first, because every app has to support it.
pub(super) fn server_icons() -> Vec<Icon> {
    vec![
        Icon::new(format!("{ASSETS}/brand/icon-512.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["512x512".to_owned()]),
        Icon::new(format!("{ASSETS}/brand/icon.svg"))
            .with_mime_type("image/svg+xml")
            .with_sizes(vec!["any".to_owned()]),
    ]
}

fn is_family(name: &str, start: &str) -> bool {
    name.strip_prefix(start)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
}

/// Give a tool its picture. The `axon` tool does everything the server can, so
/// it has the logo, and so does a tool that is not in the list yet.
pub(super) fn with_icon(tool: Tool) -> Tool {
    let icons = TOOL_ICONS
        .iter()
        .find(|(start, _)| is_family(&tool.name, start))
        .map_or_else(server_icons, |(_, icon)| {
            vec![
                Icon::new(format!("{ASSETS}/icons/{icon}.png"))
                    .with_mime_type("image/png")
                    .with_sizes(vec!["64x64".to_owned()]),
            ]
        });
    tool.with_icons(icons)
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
