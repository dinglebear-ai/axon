#!/usr/bin/env python3
"""Validate the bundled Claude Code plugin contract without build tooling."""

import json
from pathlib import Path


root = Path(__file__).resolve().parents[1]
manifest = root / "plugins/axon/.claude-plugin/plugin.json"
if not manifest.exists():
    manifest = root / ".claude-plugin/plugin.json"

plugin = json.loads(manifest.read_text(encoding="utf-8"))
for key in ("name", "description", "author"):
    if not plugin.get(key):
        raise SystemExit(f"MISSING: {manifest.relative_to(root)} {key}")
if "version" in plugin:
    raise SystemExit(f"FORBIDDEN: {manifest.relative_to(root)} version")

monitors = manifest.parent / "monitors/monitors.json"
if not monitors.exists():
    raise SystemExit(f"MISSING: {monitors.relative_to(root)}")
json.loads(monitors.read_text(encoding="utf-8"))

installer = root / "plugins/install-axon/.claude-plugin/plugin.json"
install_plugin = json.loads(installer.read_text(encoding="utf-8"))
if install_plugin.get("name") != "install-axon":
    raise SystemExit(f"INVALID: {installer.relative_to(root)} name")
if install_plugin.get("mcpServers") != "./.mcp.json":
    raise SystemExit(f"INVALID: {installer.relative_to(root)} mcpServers")
if "version" in install_plugin:
    raise SystemExit(f"FORBIDDEN: {installer.relative_to(root)} version")
if not (root / "plugins/install-axon/skills/install-axon/SKILL.md").is_file():
    raise SystemExit("MISSING: install-axon skill")
if (root / "plugins/axon/skills/install-axon").exists():
    raise SystemExit("INSTALLER SKILL remains in usage plugin")

mcp_config = root / "plugins/install-axon/.mcp.json"
if not mcp_config.exists():
    raise SystemExit(f"MISSING: {mcp_config.relative_to(root)}")
json.loads(mcp_config.read_text(encoding="utf-8"))

# Codex companions preserve the same split: usage is skills-only,
# install-axon owns the client connection.
for name in ("axon", "install-axon"):
    folder = root / "plugins" / name
    entry = folder / ".codex-plugin/plugin.json"
    manifest_codex = json.loads(entry.read_text(encoding="utf-8"))
    assert manifest_codex["name"] == name
    assert manifest_codex["license"] == "AGPL-3.0-only"
    assert "version" not in manifest_codex and "hooks" not in manifest_codex
    assert (folder / manifest_codex["skills"]).is_dir()
    if name == "axon":
        assert "mcpServers" not in manifest_codex
    else:
        server = json.loads((folder / manifest_codex["mcpServers"]).read_text(encoding="utf-8"))["mcpServers"]["axon"]
        assert server["type"] == "http"
        assert server["url"] == "http://localhost:8001/mcp"
        assert server["bearer_token_env_var"] == "AXON_HTTP_TOKEN"
        assert "headers" not in server

readme = manifest.parent.parent / "README.md"
text = readme.read_text(encoding="utf-8")
if '"action": "crawl", "subaction": "status"' in text:
    raise SystemExit(f"REMOVED PER-FAMILY LIFECYCLE in {readme.relative_to(root)}")
if '"action": "jobs", "subaction": "get"' not in text:
    raise SystemExit(f"MISSING unified jobs example in {readme.relative_to(root)}")

print("OK")
