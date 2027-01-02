# src/mcp
Last Modified: 2026-09-28

Axon MCP server crate backing the `axon mcp` command.

## Scope
- MCP transport and server wiring (`server.rs`)
- Tool request schema and strict parser (`schema.rs`)
- Runtime config loading (`config.rs`)

## Public contract
- MCP projection: `legacy`, `atomic`, or `both` through `AXON_MCP_TOOL_PROJECTION`
- Legacy compatibility tool: `axon`
- Atomic tools: unprefixed canonical leaf tools such as `query`, `jobs_get` and `jobs_cancel`
- Transport: `http`, `stdio`, or `both` through `axon mcp --transport ...`
- Legacy request shape: action-routed requests through `action` + `subaction`
- Parser is strict (no fallback action keys, no alias remapping)
- Context-safe default: large payloads written artifact-first to `~/.axon/artifacts/<context>/` (small payloads return inline)
- Canonical operations resource: `axon://schema/mcp-operations` (schemas, safety, task support and active names)
- Legacy resource preserved: `axon://schema/mcp-tool`
- MCP App resource exposed: `ui://axon/status-dashboard`
- MCP Apps capability is advertised so compatible hosts can render the dashboard widget

See source-of-truth docs:
- `docs/reference/mcp/overview.md`
- `docs/reference/mcp/tool-schema.md`

## Local development
```bash
cargo check --bin axon
cargo run --bin axon -- mcp
cargo run --bin axon -- mcp --transport stdio
cargo run --bin axon -- mcp --transport both
```

HTTP MCP transport is the default, and the CLI also supports stdio-only and dual-transport modes. See `docs/reference/mcp/overview.md`.

## Schema validation / smoke tests
Primary MCP smoke path:

```bash
bash ./scripts/test-mcp-tools-mcporter.sh
```

```bash
mcporter --config config/mcporter.json list axon --schema
mcporter --config config/mcporter.json call axon.axon action:doctor --output json
mcporter --config config/mcporter.json call axon.axon action:source source:https://example.com scope:page embed:true --output json
```

The smoke harness uses SQLite/in-process jobs. `source` is the canonical
acquisition action; `crawl`, `scrape`, `embed`, and `ingest` are supported
focused projections over the same pipeline. Use `jobs` for lifecycle work.

## Change rule
When changing tool behavior, update in the same commit:
1. `src/schema.rs` and the shared `axon-api` request DTO
2. `src/server.rs` / the focused `src/server/handlers_*.rs` module
3. `docs/reference/mcp/overview.md`
4. schema/parity tests, then regenerate `docs/reference/mcp/tool-schema.md`

## Related docs
- [Repository README](../../../README.md)
- [Architecture](../../../docs/architecture/overview.md)
- [MCP Runtime Guide](../../../docs/reference/mcp/overview.md)

The runtime `server/action_specs.rs` table owns action metadata and request-schema
callbacks. `server/tool_schema.rs` checks that it matches the typed request enum;
`server/operations.rs` derives finite leaves. `server/projection.rs` composes
routes by cloning the original dispatcher handler, while
`server/projection_call.rs` resolves fixed selectors before shared authorization,
task admission and caller-local execution context. `schema_registry.rs` offers
these views to xtask; do not add a separate generator name list.

Read [Adding an MCP action](../../../docs/development/adding-mcp-action.md) before
extending this surface. The compatibility environment spelling
`AXON_MCP_PROJECTION` is a deprecated fallback, not another setting.
