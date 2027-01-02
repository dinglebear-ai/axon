---
title: "AI sessions"
created: 2026-07-15
updated: 2027-01-02
---

# AI sessions

Axon can read your past sessions with Claude, Codex and Gemini CLI, so that you can look up what was decided, and why.

```bash
axon sessions --wait true                             # all 3
axon sessions --codex --wait true                     # only Codex
axon sessions --claude --codex --project axon --wait true
```

`--project` picks sessions of one project.

- Axon reads the files on the machine where it runs.
- Passwords and keys are removed from the text before it is stored, and the paths on your disk are not shown in results. Still, look at what is in your sessions before you let others search them.
- A session you deleted stays searchable if Axon could only see part of the list.

More: [folders, limits and problems](ingest/sessions.md), [all options](../reference/actions/sessions.md), and [following a job](../reference/runtime/jobs.md).
