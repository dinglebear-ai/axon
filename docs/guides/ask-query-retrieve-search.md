---
title: "Ask, query, retrieve and search"
created: 2026-07-15
updated: 2027-01-02
---

# Ask, query, retrieve and search

4 commands sound alike, but each does something else:

| Command | Use it when | What you get |
|---|---|---|
| `axon search` | Axon may not have read about it yet | Results from the web. `--auto-source` also reads them |
| `axon query` | You want to see the passages yourself | The best passages from what Axon has read |
| `axon retrieve` | You know the page or source | What Axon stored from it |
| `axon ask` | You want an answer | An answer written by an AI, with its sources |

## What the score means

`query` shows a score for each passage. It is only good for comparing passages of the same search. **It doesn't say how likely a passage is to be right.**

In JSON, `score_kind` says how the score was made: `dense_similarity` (how close the meaning is), `hybrid_fusion` (meaning and exact words together) or `code_search`. There is also a `rerank_score`. It is the same number, kept for older programs.

## Why results aren't always in order of score

To show you more than one source, `query` takes at most 2 passages from each page for the first places in every 10 results, and then fills up with the rest. So a lower score can stand above a higher one. Nothing is left out. If you search in one document only, the order stays as it is. `ask` picks its passages in [its own way](context-injection.md).

Passages with the same score can change places from one search to the next.

## Search only some kinds of sources

In the REST API and MCP, `query` and `ask` take a list `source_kinds`:

```json
{ "query": "Unraid parity", "source_kinds": ["web", "git"] }
```

This looks only at web pages and repositories, so your AI sessions can't crowd them out. `["session"]` looks only at sessions. Without the list, or with an empty one, Axon looks at everything. Memories have [their own search](../reference/runtime/memory.md).
