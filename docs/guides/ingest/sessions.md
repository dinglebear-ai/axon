---
title: "AI sessions in detail"
created: 2026-02-23
updated: 2027-01-02
---

# AI sessions in detail

Axon reads your sessions with Claude, Codex and Gemini CLI. The [short guide](../sessions.md) shows how to start.

## Where Axon looks

| App | Folder | Files |
|---|---|---|
| Claude Code | `~/.claude/projects/` | JSONL |
| Codex | `~/.codex/sessions/` | JSONL |
| Gemini CLI | `~/.gemini/history/` and `~/.gemini/tmp/` | JSON |

These are the folders on the machine where Axon runs. If Axon runs on a server, it can't see the sessions on your laptop. A download of your chats from claude.ai or ChatGPT looks different and can't be read.

```bash
axon sessions --wait true                            # every folder that is there
axon sessions --codex --project axon --wait true     # one app and one project

# one file
axon "session:codex:$HOME/.codex/sessions/2026/07/15/session.jsonl" --wait true
```

Each folder is a job of its own, so you can get several results. Without `--wait true`, the work goes on in the background. Follow it with `axon jobs get <job_id>` and `axon jobs events <job_id>`.

Apps use the same name, `session:<app>:<path>`, with `POST /v1/sources` or the MCP action `source`.

## What is stored

- What you and the AI wrote, as plain text. Passwords and keys that Axon recognizes are removed first.
- Which app it was, and a made-up ID for the session. Not the path, the project or the Git branch. `--project` only chooses which files are read.

Axon reads each file as a whole, and there is no limit on its size. Very large sessions need a lot of memory.

## Reading them again

Run the same command again. Only new and changed sessions are read. Nothing happens by itself: the Claude Code plugin doesn't read sessions when you start a chat. `axon memory context` looks up [memories](../../reference/runtime/memory.md), not sessions.

## When something doesn't work

- **Nothing is found.** Check that the folders are there, and that Axon runs as the same user.
- **A file is refused.** It has to be in one of the folders above, have the right ending, and not be a link. Don't read it as an ordinary file instead, because then passwords in it are treated less carefully.
- **The text is empty or odd.** The app may have changed how it saves sessions. Please report it.
- **The job doesn't move.** See [jobs](../../reference/runtime/jobs.md).

## For developers

- [The adapter](../../../crates/axon-adapters/src/sessions.rs), [finding files](../../../crates/axon-adapters/src/sessions/discovery.rs) and [checking them](../../../crates/axon-adapters/src/sessions/selection.rs)
- [Reading each format](../../../crates/axon-adapters/src/sessions/decode.rs) and [the fields that may be stored](../../../crates/axon-adapters/src/sessions/metadata.rs)
- [The command](../../../crates/axon-cli/src/commands/sessions.rs) and [its options](../../reference/actions/sessions.md)
- How passwords are removed: [redaction](../../reference/runtime/redaction.md). Stored fields: [fields reference](../../reference/sources/metadata-payload.md)

If a list of sessions was cut off, sessions that are missing from it must not be removed. `AXON_SESSION_INGEST_MAX_BYTES` is no longer read.

To add an app, extend finding, checking and reading in `axon-adapters`, and follow [adding a source](../../development/adding-source.md). Test the text, hidden passwords, allowed fields, refused paths, cut-off lists, and new, changed, removed and unchanged files. Tests: [adapter](../../../crates/axon-adapters/src/sessions_tests.rs), [formats](../../../crates/axon-adapters/src/sessions/decode_tests.rs), [command](../../../crates/axon-cli/src/commands/sessions_tests.rs).
