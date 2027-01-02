---
title: "More about axon ask"
created: 2026-05-07
updated: 2027-01-02
---

# More about axon ask

`axon ask` finds passages in what Axon has read, and has an AI write an answer from them. Every claim has a mark such as `[S1]`, and the sources are listed at the end.

## Follow-up questions

```bash
axon ask "how does the cache work?"
axon ask -c "and how do I turn it off?"
```

`-c` (or `--follow-up`) takes the last questions and answers into account.

- `--session <name>` keeps several conversations apart, and `--resume <name>` goes on with one.
- `--new-session` or `--reset-session` starts over.

Without a name, Axon goes on with the last conversation. They are kept in `~/.axon/ask-sessions/`. Each answer still has to come from your sources.

## How the answer is shown

The answer appears while it is written. `--no-stream` shows it when it is complete. `--json` and `--explain` always wait.

## Which AI

Gemini CLI, unless you choose another one. See [configuration](configuration.md#llm-runtime). Axon never lets the AI use tools while it answers. If it tries, the command fails.

## Why did I get this answer?

```bash
axon ask --explain --json "<question>"
```

This doesn't ask the AI. It shows which passages were found, which were dropped and why, and in which order the rest would go to the AI. `--diagnostics` shows only the numbers.

[How ask picks its passages](context-injection.md) explains the scores.

## For developers

Check a change to searching or answering in this order:

1. The unit tests.
2. `scripts/evaluate-retrieval.sh`, or with `ALLOW_MISS=1` while you try things out.
3. Before a release: `axon evaluate`, `scripts/evaluate-ask-golden.sh` and `scripts/bench-ask.sh`. These are slow.

See [speed](../perf/README.md), [test questions](../eval/README.md) and the [quality report of May 2026](../perf/quality-parity-2026-05-07.md).
