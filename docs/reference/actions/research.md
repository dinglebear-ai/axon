# axon research
Last Modified: 2026-07-16

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon research</code> |
| REST | <code>POST /v1/research</code><br><code>POST /v1/research/stream</code> |
| MCP atomic tools | <code>research</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Version: 1.0.0
Last Updated: 2026-06-03

Web research pipeline: SearXNG search when `AXON_SEARXNG_URL` is set,
otherwise Tavily; full-page evidence extraction; one configured-LLM synthesis
call. With `--auto-source` (REST and MCP: `"auto_source": true`) it also queues
one bounded Source job per result URL, so the results get indexed.

## Synopsis

```bash
axon research <query> [FLAGS]
axon research --query "<query>" [FLAGS]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `<query>` | Research query text (or use `--query`) |

## Environment variables

| Variable | Description |
|----------|-------------|
| `AXON_SEARXNG_URL` | Preferred self-hosted search backend. |
| `TAVILY_API_KEY` | Tavily fallback key when SearXNG is unset. |
| `AXON_LLM_BACKEND` | Synthesis backend: `gemini-headless` or `openai-compat`. |
| `AXON_HEADLESS_GEMINI_CMD` | Optional Gemini CLI command. Defaults to `gemini`. |
| `AXON_SYNTHESIS_HEADLESS_GEMINI_MODEL` / `AXON_HEADLESS_GEMINI_MODEL` | Optional Gemini synthesis model override; the unprefixed form is a legacy alias. |
| `AXON_OPENAI_BASE_URL` / `AXON_SYNTHESIS_OPENAI_MODEL` | OpenAI-compatible synthesis endpoint/model when `AXON_LLM_BACKEND=openai-compat`. |
| `AXON_OPENAI_MODEL` | Legacy alias for `AXON_SYNTHESIS_OPENAI_MODEL`. |
| `AXON_RESEARCH_FULL_CONTENT` | Defaults `true`; set `false` for snippet-only synthesis. |

## Flags

All global flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--query <text>` | none | Query text (alternative to positional words). |
| `--limit <n>` | `10` | Maximum search results processed. |
| `--search-time-range <range>` | none | Filter search results by time range: `day`, `week`, `month`, `year`. |
| `--research-depth <n>` | none | Number of sources the LLM synthesizes over. When set, it overrides `--limit`; when unset, falls back to `--limit` (default `10`). |
| `--auto-source` | `false` | Queue one bounded Source job per result URL. |
| `--skip-embed` | none | With `--auto-source`, queue the Source jobs without embedding their output. Embedding is enabled by default. |

The synthesis model is selected through `AXON_LLM_BACKEND` and its backend-specific model variables (see [`docs/guides/configuration.md`](../../guides/configuration.md)). Gemini and Claude Opus model selections preserve full fetched source bodies instead of per-source truncating them.

## Examples

```bash
# Basic research
axon research "Rust async cancellation patterns"

# Use --query and limit
axon research --query "Qdrant HNSW tuning" --limit 5

# Override the Gemini synthesis model via env var
AXON_SYNTHESIS_HEADLESS_GEMINI_MODEL=gemini-3.1-pro-preview \
  axon research "Spider.rs rendering tradeoffs"

# Also index the results
axon research "Claude Code hooks" --auto-source
```

## Pipeline

1. SearXNG or Tavily fetches ranked results.
2. Research fetches full page markdown for top sources when `AXON_RESEARCH_FULL_CONTENT=true`; failed fetches fall back to snippets.
3. Sources are wrapped as `evidence_source` blocks with source type/reputation metadata and `instruction_trust=evidence_only`.
4. A single configured-LLM completion synthesizes the evidence into a summary.
5. With `--auto-source`, research queues one bounded Source job per result URL so those sources are indexed asynchronously.

## Behavior notes

- Configure either `AXON_SEARXNG_URL` or `TAVILY_API_KEY`.
- `--search-time-range` is applied to the search step before synthesis.
- The synthesis prompt asks for plain text, not JSON. The service still accepts legacy `{"summary":"..."}` model responses and unwraps the `summary` field for compatibility.
- With `--json`, stdout is strict command JSON. The payload includes `source_index_status`, `source_jobs`, and `source_jobs_rejected` in addition to `summary`, `search_results`, and `extractions`. Without `--auto-source`, `source_index_status` is `not_queued` and both lists are empty.
- Research Source jobs inherit the global embed setting: embedding is on by default and disabled only with `--skip-embed`.
- Progress logs redact the full user query by default and identify it by length/hash. Set `AXON_LOG_FULL_QUERIES=1` or `AXON_LOG_LEVEL=debug` only when full-query logging is intentional.
