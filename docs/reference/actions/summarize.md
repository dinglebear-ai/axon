# axon summarize
Last Modified: 2026-05-19

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon summarize</code> |
| REST | <code>POST /v1/summarize</code><br><code>POST /v1/summarize/stream</code> |
| MCP atomic tools | <code>summarize</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Scrape one or more URLs as markdown, inject the scraped context into the configured LLM backend, and return a brief summary.

## Synopsis

```bash
axon summarize <url>...
axon summarize --urls "https://a.example,https://b.example"
```

## Arguments

| Argument | Description |
|----------|-------------|
| `<url>...` | One or more URLs to scrape and summarize |

## Flags

All global scrape/config flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--render-mode <mode>` | `auto-switch` | Fetch mode: `http`, `chrome`, or `auto-switch`. |
| `--urls <csv>` | none | Comma-separated URL list. |
| `--url-glob <glob>` | none | Expand URL patterns before summarizing. |
| `--root-selector <selector>` | none | Scope page extraction before summarization. |
| `--exclude-selector <selector>` | none | Remove elements before summarization. |
| `--json` | `false` | Emit the typed `SummarizeResult` payload. |

## Behavior

- Runs synchronously.
- Uses `services::summarize::summarize`, which is shared by CLI, REST, and MCP.
- Scrapes pages through the normal scrape service with markdown output.
- Does not hardcode a model; the request goes through `core::llm` and the configured LLM backend. The default is Gemini headless; `AXON_LLM_BACKEND=openai-compat` uses an OpenAI-compatible chat-completions endpoint.
- Treats scraped page content as untrusted context in the LLM prompt.
- Accepts at most 10 URLs per request.
- Generic CLI client-to-server forwarding was removed in 5.0.0. `AXON_SERVER_URL` does not route `axon summarize` through HTTP; call the `/v1/summarize` REST route or MCP HTTP endpoint directly when using `axon serve` as a remote service.

## Examples

```bash
axon summarize https://example.com
axon summarize https://a.example https://b.example
axon summarize --urls "https://a.example,https://b.example" --json
axon summarize https://example.com --json
```

## API and MCP

REST:

```http
POST /v1/summarize
{ "url": "https://example.com" }
```

MCP/action API:

```json
{ "action": "summarize", "url": "https://example.com" }
{ "action": "summarize", "urls": ["https://a.example", "https://b.example"] }
```
