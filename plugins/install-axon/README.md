# install-axon

The guided `install-axon` skill and Axon HTTP MCP client connection. Use it to install, secure, connect, and verify Axon through the canonical installer and setup surfaces. `.mcp.json` targets `${user_config.server_url}/mcp` with the configured bearer token. The separate `axon` plugin contains research, ingestion, retrieval, and operator skills.

## Codex local development

The Codex compatibility manifest points at `.codex.mcp.json`. It connects to
the existing local HTTP server at `http://localhost:8001/mcp` and reads the
bearer credential from `AXON_HTTP_TOKEN`, not from plugin source. See the
[MCP connection guide](../../docs/reference/mcp/connect.md) for a remote or
OAuth-configured server. The standalone usage plugin remains skills-only.
