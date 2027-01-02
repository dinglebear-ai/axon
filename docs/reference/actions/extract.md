# axon extract
Last Modified: 2026-06-07

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon extract</code><br><code>axon extract cancel</code><br><code>axon extract cleanup</code><br><code>axon extract clear</code><br><code>axon extract errors</code><br><code>axon extract list</code><br><code>axon extract recover</code><br><code>axon extract status</code><br><code>axon extract worker</code> |
| REST | <code>POST /v1/extract</code> |
| MCP atomic tools | <code>extract_start</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Version: 1.0.0
Last Updated: 20:29:46 | 03/03/2026 EST

Extract structured data from one or more URLs using deterministic parsers with LLM fallback. Supports async job mode (default) and synchronous inline extraction (`--wait true`).

## Synopsis

```bash
axon extract <url>... --query "<prompt>" [FLAGS]
axon extract --urls "<url1>,<url2>" --query "<prompt>" [FLAGS]
axon extract <SUBCOMMAND> [ARGS]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `<url>...` | One or more URLs to extract from |

## Required inputs

- At least one URL through positional args, `--urls`, or `--url-glob`. Extract errors out if no URL is supplied.
- `--query <prompt>` is strongly recommended. It is not enforced by the parser, an empty prompt falls back to deterministic parsers only and skips the LLM extraction pass, but most useful extractions need a prompt.

## Job subcommands

```bash
axon extract status <job_id>
axon extract cancel <job_id>
axon extract errors <job_id>
axon extract list
axon extract cleanup
axon extract clear
axon extract worker
axon extract recover
```

## Flags

All global flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--query <text>` | none | Extraction prompt (recommended; empty prompt skips the LLM pass). |
| `--wait <bool>` | `false` | `false`: enqueue extract job. `true`: run extraction inline and block. |
| `--max-pages <n>` | `1` when omitted, `0` when explicitly uncapped | Passed to extract web runner as the page traversal limit. |
| `--output-dir <dir>` | `.cache/axon-rust/output` | Base path for extract artifacts. |
| `--output <path>` | none | Summary JSON output path (sync mode). |
| `--json` | `false` | JSON output for enqueue/status and sync summary. |

LLM fallback extraction runs through the configured LLM backend. Gemini headless
is the default; configure its model with `AXON_SYNTHESIS_HEADLESS_GEMINI_MODEL`
(legacy alias: `AXON_HEADLESS_GEMINI_MODEL`) and the binary with
`AXON_HEADLESS_GEMINI_CMD`; see [`docs/guides/configuration.md`](../../guides/configuration.md). The legacy
`--openai-*` flags and `OPENAI_*` env vars were removed in 3.0.0.

## Examples

```bash
# Async extract job (default)
axon extract https://example.com/pricing --query "extract plan names and monthly prices"

# Synchronous extraction
axon extract https://example.com/docs --query "extract API endpoints" --wait true

# Multiple URLs from CSV
axon extract --urls "https://a.dev,https://b.dev" --query "extract contact info"

# Job status
axon extract status 550e8400-e29b-41d4-a716-446655440000

# Enqueue locally and print JSON
axon extract https://example.com --query "extract title" --json
```

## Sync output artifacts

When `--wait true`, extract writes:
- Summary JSON: `<output-dir>/extract-summary.json` (or `--output` path)
- NDJSON items: `<output-dir>/extract-items.ndjson`

Sync extract summary artifacts are written through the shared service artifact
writer, which rejects paths outside the output root and uses a temporary file
plus rename to avoid partial final files.

Summary includes page counts, deterministic vs LLM fallback counts, token usage, parser hit counts, and per-run stats.

## Behavior notes

- Async mode returns immediately with a job ID.
- Generic CLI client-to-server forwarding was removed in 5.0.0. `AXON_SERVER_URL` does not route `axon extract` through HTTP; call the `/v1/extract` REST route or MCP HTTP endpoint directly when using `axon serve` as a remote service.
- `clear` is destructive and prompts unless `--yes` is passed.
- `extract` runs URLs concurrently in sync mode and aggregates metrics across runs.
