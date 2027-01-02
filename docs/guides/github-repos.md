---
title: "GitHub repositories"
created: 2026-07-15
updated: 2027-01-02
---

# GitHub repositories

```bash
axon https://github.com/owner/repository --wait true              # the files
axon https://github.com/owner/repository/issues/123 --wait true   # one issue
axon https://github.com/owner/repository/pull/456 --wait true     # one pull request
```

The first line reads the files of the newest version. It doesn't read issues, pull requests, releases or the wiki. Give Axon their addresses one by one.

For private repositories, or when GitHub says you ask too often, put a `GITHUB_TOKEN` in `~/.axon/.env`.

Run the same command again to read what changed. Files that are the same aren't read twice.

More: [how it works and its limits](ingest/github.md), and [GitLab](ingest/gitlab.md).
