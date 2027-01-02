# axon suggest
Last Modified: 2026-06-13

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon suggest</code> |
| REST | <code>POST /v1/suggest</code> |
| MCP atomic tools | <code>suggest</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Suggest new documentation URLs to index. The command inspects already indexed URLs/domains, prompts an LLM for complementary source targets, then filters out already-indexed matches.

## Synopsis

```bash
axon suggest [focus] [FLAGS]
axon suggest --query "<focus>" [FLAGS]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `[focus]` | Optional focus text for suggestions (also accepted through `--query`). |

## Environment variables

| Variable | Description |
|----------|-------------|
| `QDRANT_URL` | Qdrant base URL (reads indexed URLs/domains). |
| `AXON_LLM_BACKEND` | Completion backend. Defaults to `gemini-headless`; set `openai-compat` for OpenAI-compatible chat completion endpoints. |
| `AXON_HEADLESS_GEMINI_CMD` | Optional Gemini CLI command. Defaults to `gemini`. |
| `AXON_SYNTHESIS_HEADLESS_GEMINI_MODEL` / `AXON_HEADLESS_GEMINI_MODEL` | Optional Gemini synthesis model override; the unprefixed form is a legacy alias. |
| `AXON_OPENAI_BASE_URL` / `AXON_SYNTHESIS_OPENAI_MODEL` | OpenAI-compatible endpoint/model when `AXON_LLM_BACKEND=openai-compat`. |
| `AXON_OPENAI_MODEL` | Legacy alias for `AXON_SYNTHESIS_OPENAI_MODEL`. |

`suggest` uses Qdrant state and the configured LLM backend.

## Flags

All global flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--query <text>` | none | Focus text (alternative to positional argument). |
| `--limit <n>` | `10` | Desired number of suggested URLs (clamped to 1..100). |
| `--collection <name>` | `axon` | Qdrant collection to analyze. Also settable through `AXON_COLLECTION`. |
| `--json` | `false` | Emits `{"suggestions": [{"url": "...", "reason": "..."}]}` JSON object. |

Note: `suggest` runs synchronously and does not enqueue jobs.

## Examples

```bash
# Generic suggestions
axon suggest

# Focus on a topic
axon suggest "watch scheduler internals"

# Ask for more candidates
axon suggest "MCP server operations" --limit 20

# JSON output
axon suggest "qdrant filtering docs" --json
```

Plain-text output prints one suggestion per line as:

```text
https://example.com/docs<TAB>Reason from model
```

## Tuning environment variables

| Variable | Default | Description |
|----------|---------|-------------|
| `AXON_SUGGEST_BASE_URL_LIMIT` | `250` | Domain facet sample size for prompt context. |
| `AXON_SUGGEST_EXISTING_URL_LIMIT` | `500` | Max indexed URLs included in the LLM prompt. |
| `AXON_SUGGEST_INDEX_LIMIT` | `50000` | Max indexed URLs loaded for duplicate filtering. |

## Notes

- `suggest` requires existing indexed content. If collection is empty, index a source first, for example with `axon <url> --scope docs` or `axon scrape <url>`.
- Only absolute `http/https` suggestions are accepted.
- Already-indexed URL variants are filtered out before final output.
- Suggestion reasons are preserved through the vector suggestion parser, service layer, CLI JSON output, and MCP-facing service contract.
