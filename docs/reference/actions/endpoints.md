# endpoints

Last Modified: 2026-05-21

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon endpoints</code> |
| REST | <code>POST /v1/endpoints</code> |
| MCP atomic tools | <code>endpoints</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Discover API-like endpoints from a target page without storing, embedding, or
queuing work by default.

```bash
axon endpoints https://example.com --json
axon endpoints https://example.com --first-party-only true
axon endpoints https://example.com --include-bundles true --max-scripts 40 --max-scan-bytes 8388608
axon endpoints https://example.com --verify --json
axon endpoints https://example.com --capture-network --json
axon endpoints https://example.com --probe-rpc --json
axon endpoints https://example.com --probe-rpc --probe-rpc-subdomains --json
```

## Flags

| Flag | Default | Description |
|------|---------|-------------|
| `--include-bundles <bool>` | `true` | Fetch and scan first-party JavaScript bundles. |
| `--first-party-only <bool>` | `false` | Return only endpoints on the target page's host. |
| `--unique-only <bool>` | `true` | Deduplicate by normalized endpoint URL. |
| `--max-scripts <n>` | `40` | Maximum script bundle URLs to fetch and scan. |
| `--max-scan-bytes <n>` | `8388608` (8 MiB) | Maximum HTML plus JavaScript bytes to scan. |
| `--verify` | `false` | Probe discovered HTTP endpoints without credentials (Layer 2). |
| `--capture-network` | `false` | Capture browser network requests. Runs page code and requires Chrome (Layer 3). |
| `--probe-rpc` | `false` | Probe discovered endpoints for JSON-RPC 2.0 / MCP / ACP protocol support. |
| `--probe-rpc-subdomains` | `false` | Also probe `mcp.<apex>` subdomain candidates for MCP/JSON-RPC. No-op without `--probe-rpc`. |

The REST route `POST /v1/endpoints` accepts matching JSON fields:
`include_bundles`, `first_party_only`, `unique_only`, `max_scripts`,
`max_scan_bytes`, `verify`, `capture_network`, `probe_rpc`, and
`probe_rpc_subdomains`.

## Layers

Layer 1 is static discovery. Axon fetches the target page through the
SSRF-guarded HTTP client, parses inline scripts and `<script src>` references,
fetches bounded first-party JavaScript bundles, and scans text for API-like
relative paths, absolute HTTP(S) URLs, GraphQL endpoints, and WebSocket URLs.
JavaScript is not run in this layer.

Layer 2 is optional verification with `--verify`. Axon resolves relative
endpoints against the page origin and probes HTTP endpoints without cookies,
passwords and keys, or CLI `--header` values. Verification uses short timeouts,
conservative concurrency, SSRF validation immediately before every probe, and
safe unauthenticated methods. Probe failures are reported per endpoint and do
not make the command fail.

Layer 3 is optional browser network capture with `--capture-network`. This mode
runs page code and can trigger real network calls. It requires a configured
Chrome endpoint and fails clearly when Chrome capture is unavailable.

Layer 4 is optional protocol probing with `--probe-rpc`. Axon probes discovered
endpoints for JSON-RPC 2.0 / MCP / ACP protocol support and annotates each probed
endpoint with an `rpc_probe` result. With `--probe-rpc-subdomains` it also probes
synthesized `mcp.<apex>` subdomain candidates (reported under `mcp_candidates`);
that flag is a no-op without `--probe-rpc`.

`--probe-rpc` / `probe_rpc` is active probing. It sends unauthenticated
fingerprint requests to discovered HTTP endpoints and should be enabled only
when that network activity is acceptable for the target.

## Output

JSON output returns:

- `url`
- `endpoints[]` with `value`, `normalized_url`, `kind`, `first_party`,
  `source`, `source_url`, optional `verified`, and optional `rpc_probe`
  (present when `--probe-rpc` is set)
- `mcp_candidates` (present when `--probe-rpc-subdomains` is set)
- `hosts`
- `scripts_discovered`
- `bundles_fetched`
- `bundles_scanned`
- `truncated`
- `warnings`
- `elapsed_ms`

Endpoint kinds are `relative_path`, `absolute_url`, `graphql`, and
`websocket`. Sources are `inline_script`, `script_bundle`, `html_attribute`,
and `network_capture`.

## Security and scope

Endpoint discovery performs active outbound network I/O: it fetches the target
page, fetches first-party JavaScript bundles, optionally probes discovered
endpoints, and optionally runs page code in Chrome to observe runtime
requests. All public access (MCP `action=endpoints`, REST `/v1/endpoints`)
requires the `axon:write` scope. A future offline-only parse mode over
already-stored HTML/JS may require only `axon:read`.

Bundle fetches and verification probes are always anonymous: no cookies, no
passwords and keys, no CLI `--header` values, and no stored auth are forwarded.
Credential-like query parameters and fragments are redacted from reports and
logs.

Verification probes use `HEAD` first with `OPTIONS` fallback when `HEAD` returns
405 or 501. `GET` fallback is not implemented in the initial Layer 2.

Chrome network capture blocks unsafe browser requests before Chrome dispatches
them using CDP `Fetch.enable` request interception. Private, loopback,
link-local, `.local`, and `.internal` targets are rejected at the network
level, not filtered from the results after the fact.

## Resource controls

All defaults match the bead w2wf acceptance criteria and are enforced
process-wide through semaphores:

| Control | Default | Env Override |
|---------|---------|--------------|
| Script count cap (`--max-scripts`) | 40 | none |
| Scan byte cap (`--max-scan-bytes`) | 8,388,608 bytes (8 MiB) | none |
| Endpoint output cap | 2,000 | none |
| Page fetch byte cap | 4,194,304 bytes (4 MiB) | none |
| Bundle fetch byte cap | 2,097,152 bytes (2 MiB) | none |
| Bundle fetch global semaphore | 8 concurrent across all requests | `AXON_ENDPOINT_BUNDLE_CONCURRENCY` |
| Verification probe cap | 100 endpoints | none |
| Verification concurrency | 4 per request | none |
| Verification timeout | 2 seconds per probe | none |
| Verification global semaphore | 16 concurrent across all requests | `AXON_ENDPOINT_VERIFY_CONCURRENCY` |
| Chrome capture request-event cap | 500 | none |
| Chrome page-load timeout | 15 seconds | none |
| Chrome network-idle timeout | 5 seconds | none |
| Chrome capture global semaphore | 1 concurrent across all requests | `AXON_ENDPOINT_CHROME_CONCURRENCY` |

Bundle fetches enforce content-type checks (JavaScript-like types only) and
short timeouts. Bundles with non-JavaScript content types are skipped with a
warning, not a fatal error.
