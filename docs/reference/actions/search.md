# axon search
Last Modified: 2026-07-16

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon search</code> |
| REST | <code>POST /v1/search</code> |
| MCP atomic tools | <code>search</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Version: 1.0.0
Last Updated: 20:29:46 | 03/03/2026 EST

Web search through SearXNG when `AXON_SEARXNG_URL` is configured, otherwise Tavily.
Returns ranked results (title, URL, snippet) and queues nothing by default. Set
`--auto-source` (REST and MCP: `"auto_source": true`) to also enqueue one
bounded Source job per result URL, so the hits are indexed into Qdrant. Runs
synchronously.

## Related retrieval commands

| Command | Meaning |
|---|---|
| `search` | External web discovery; queues bounded Source jobs for results only with `--auto-source`. |
| `query` | Ranked semantic search over content already indexed in Qdrant. |
| `retrieve` | Stored content lookup/reconstruction by known URL or source identity. |
| `ask` | RAG synthesis over indexed context with an LLM answer. |

Search indexing uses the same SourceRequest path as `axon <source>`.

## Synopsis

```bash
axon search <query> [FLAGS]
axon search --query "<query>" [FLAGS]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `<query>` | Search query text (or use `--query`) |

## Required environment variables

| Variable | Description |
|----------|-------------|
| `AXON_SEARXNG_URL` | Optional self-hosted SearXNG base URL. When set, search uses its JSON API. |
| `TAVILY_API_KEY` | Tavily API key used as the fallback when SearXNG is unset. |

## Flags

All global flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--query <text>` | none | Query text (alternative to positional words). |
| `--limit <n>` | `10` | Number of results to print. |
| `--search-time-range <range>` | none | Optional time filter: `day`, `week`, `month`, `year`. Invalid values are rejected by clap at parse time. |
| `--auto-source` | `false` | Queue one bounded Source job per result URL. |

## Examples

```bash
# Positional query
axon search "rust async channels"

# --query form
axon search --query "qdrant indexing best practices"

# Limit results + time range
axon search "tokio task cancellation" --limit 5 --search-time-range month

# Also index the results
axon search "qdrant indexing best practices" --auto-source
```

## Output

In human mode, `search` prints:
- Numbered result position
- Title
- URL
- Snippet (if present)
- With `--auto-source`, a summary of the queued Source jobs (and any rejected URLs)

With `--json`, the payload includes: `query`, `limit`, `offset`,
`search_time_range`, `results`, `source_index_status`, `source_jobs`, and
`source_jobs_rejected`. Without `--auto-source`, `source_index_status` is
`not_queued` and both job lists are empty. Otherwise, each job is a canonical Source job created from a
bounded page-scoped `SourceRequest`.

## Behavior notes

- `search` runs synchronously (the SearXNG/Tavily search and any Source-job enqueue both happen inline).
- With `--auto-source`, `search` enqueues one bounded Source job per result URL (`search_and_index_sources` in `axon-services`). The Source jobs themselves run asynchronously through the in-process worker pool.
- With `--auto-source`, if results were found but no URLs could be queued for Source indexing, `search` exits with an error reporting the first rejection reason.
- `--wait` is not honored by `search` itself; inspect enqueued work with `axon jobs list` or `GET /v1/jobs`.
- With `--json`, output is strict JSON on stdout.
