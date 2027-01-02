---
title: "GitLab"
created: 2026-05-20
updated: 2027-01-02
---

# GitLab

```bash
axon https://gitlab.com/gitlab-org/gitlab-runner --wait true
axon https://gitlab.com/group/subgroup/project --wait true
axon https://gitlab.example.com/group/project --wait true
```

Axon reads the files of the newest version. It doesn't read issues, merge requests or the wiki.

Always give the full address. Your own GitLab is recognized if its address starts with `gitlab.`. If it doesn't, add `.git` to the end of the address.

For private projects, put a `GITLAB_TOKEN` in `~/.axon/.env`. Axon doesn't write it into the address.

Everything else works as on [GitHub](github.md).
