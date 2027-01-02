use std::path::Path;

use axon_core::config::{Config, McpToolProjection};
use rmcp::ServerHandler;

use super::super::{AxonMcpServer, projection::build_router};
use super::{ASSETS, TOOL_ICONS, is_family, server_icons};

fn assert_file_exists(src: &str) {
    let file = src.strip_prefix(ASSETS).expect("icon in assets");
    let path = format!("{}/../../assets{file}", env!("CARGO_MANIFEST_DIR"));
    assert!(Path::new(&path).is_file(), "{path} is missing");
}

#[test]
fn every_tool_has_its_own_icon() {
    let tools = build_router(McpToolProjection::Both).list_all();
    assert!(tools.len() > TOOL_ICONS.len());
    let mut without = Vec::new();
    for tool in tools {
        let icons = tool.icons.expect("tool icons");
        assert_file_exists(&icons[0].src);
        if tool.name != "axon" && !icons[0].src.contains("/icons/") {
            without.push(tool.name);
        }
    }
    assert!(without.is_empty(), "no icon for {without:?}");
}

#[test]
fn every_listed_icon_is_used_and_exists() {
    let tools = build_router(McpToolProjection::Both).list_all();
    for (start, icon) in TOOL_ICONS {
        assert_file_exists(&format!("{ASSETS}/icons/{icon}.png"));
        assert!(
            tools.iter().any(|tool| is_family(&tool.name, start)),
            "no tool starts with {start}"
        );
    }
    for icon in server_icons() {
        assert_file_exists(&icon.src);
    }
}

#[test]
fn the_server_shows_its_logo() {
    let info = AxonMcpServer::new(Config::default()).get_info();
    assert_eq!(info.server_info.icons, Some(server_icons()));
}
