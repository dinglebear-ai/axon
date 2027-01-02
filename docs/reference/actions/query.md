# axon query
Last Modified: 2026-06-01

<!-- BEGIN GENERATED ACTION SURFACES -->
## Surfaces

| Surface | Entry point |
|---|---|
| CLI | <code>axon query</code> |
| REST | <code>POST /v1/query</code> |
| MCP atomic tools | <code>query</code> |
| Shared service ownership | [axon-services](../../../crates/axon-services/src/lib.rs) and the owning domain crate; see [crate ownership](../../architecture/crate-ownership.md) |

MCP names describe the atomic projection. The legacy `axon` tool uses the corresponding action/subaction selectors; `both` exposes both projections. Discover the running server before calling. [MCP contract](../mcp/tool-schema.md) owns exact schemas and selectors.

Family-level navigation does not imply identical suboperations or request shapes across transports.
<!-- END GENERATED ACTION SURFACES -->


Semantic vector search against the local Qdrant collection. The command embeds the query with TEI, searches Qdrant, reranks candidates, and returns diversified results with snippets.

## Related retrieval commands

| Command | Meaning |
|---|---|
| `search` | External web discovery; queues bounded Source jobs for results only with `--auto-source`. |
| `query` | Ranked semantic search over content already indexed in Qdrant. |
| `retrieve` | Stored content lookup/reconstruction by known URL or source identity. |
| `ask` | RAG synthesis over indexed context with an LLM answer. |

## Synopsis

```bash
axon query <text> [FLAGS]
axon query --query "<text>" [FLAGS]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `<text>` | Query text (positional, or through `--query`). |

## Required environment variables

| Variable | Description |
|----------|-------------|
| `TEI_URL` | TEI embeddings base URL. |
| `QDRANT_URL` | Qdrant base URL. |

`query` searches Qdrant through TEI embeddings.

## Flags

All global flags apply. Key flags:

| Flag | Default | Description |
|------|---------|-------------|
| `--query <text>` | none | Query text (alternative to positional argument). |
| `--limit <n>` | `10` | Number of query results to return. |
| `--collection <name>` | `axon` | Qdrant collection to search. Also settable through `AXON_COLLECTION`. |
| `--diagnostics` | `false` | Adds per-result debug fields in human output (`vector_score`, full URL). |
| `--since <date>` | none | Filter results to content indexed on or after this date. Accepts `7d`, `30d`, `1w`, `YYYY-MM-DD`, or RFC3339. |
| `--before <date>` | none | Filter results to content indexed on or before this date. Same formats as `--since`. |
| `--no-hybrid-search` | `false` | Disable hybrid (dense + BM42 sparse + RRF) retrieval; force dense-only. Overrides `AXON_HYBRID_SEARCH=true`. |
| `--json` | `false` | Machine-readable output (one JSON object per result line). |

Note: `query` runs synchronously and does not enqueue jobs.

## Examples

```bash
# Basic query
axon query "embedding pipeline"

# Using --query
axon query --query "tokio worker lane reconnect"

# Limit results
axon query "qdrant payload schema" --limit 5

# Diagnostics
axon query "ranking heuristics" --diagnostics
```

## Notes

- Result ranking uses rerank score for final ordering and diversity selection.
- `--wait` has no effect for `query` (command is inline).
