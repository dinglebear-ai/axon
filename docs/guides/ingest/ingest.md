---
title: "Repositories, Reddit, YouTube and sessions"
created: 2026-03-09
updated: 2027-01-02
---

# Repositories, Reddit, YouTube and sessions

Everything Axon reads works the same way: you give `axon` an address, and it finds out what it is.

```bash
axon https://github.com/owner/repository --wait true
```

| Guide | What it covers |
|---|---|
| [GitHub](github.md) | Repositories, issues, pull requests and releases |
| [GitLab](gitlab.md) | Repositories on gitlab.com or your own GitLab |
| [Reddit](reddit.md) | Subreddits and threads |
| [YouTube](youtube.md) | Videos |
| [AI sessions](sessions.md) | Your past sessions with Claude, Codex and Gemini CLI |

Gitea and Forgejo repositories work if their address starts with `gitea.` or `forgejo.`, and any other Git server works if the address ends in `.git`. For feeds, give the address of the RSS, Atom or JSON feed. If Axon takes it for a web page, put `feed:` in front.

## What you need

| For | You need |
|---|---|
| Everything | Qdrant and TEI running. `axon doctor` checks them |
| YouTube | The program `yt-dlp` |
| Reddit | `REDDIT_CLIENT_ID` and `REDDIT_CLIENT_SECRET` |
| Private repositories, or many requests | `GITHUB_TOKEN`, `GITLAB_TOKEN` or `GITEA_TOKEN` |

Put tokens in `~/.axon/.env`. See [configuration](../configuration.md#ingest-credentials).

## For developers

Every source is one job in the shared jobs database. The tables are in the [database reference](../../reference/runtime/database-schema.md), and the scopes each source knows are in the [list of scopes](../../reference/sources/adapter-scopes.md).
