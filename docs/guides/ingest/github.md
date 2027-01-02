---
title: "GitHub"
created: 2026-02-23
updated: 2027-01-02
---

# GitHub

```bash
axon https://github.com/owner/repository --wait true
axon https://github.com/owner/repository/issues/123 --wait true
axon https://github.com/owner/repository/pull/456 --wait true
```

- **A repository**: Axon reads the files of the newest version. It doesn't read the history, submodules, issues, pull requests, releases or the wiki.
- **An issue, pull request or release**: Axon reads that one page from GitHub.

To leave out folders, use `--exclude-path docs/old/`. You can use it several times. What `.gitignore` leaves out is never read.

## Private repositories

Put a `GITHUB_TOKEN` that may read the repository in `~/.axon/.env`. Axon only sends it to GitHub, and it doesn't show up in the list of running programs. Don't put a token into an address.

Getting the files may take up to 300 seconds. After that, the job fails.

## Reading it again

Run the same command again. Axon compares the files, stores new and changed ones and removes deleted ones. If it could only see part of the repository, it doesn't remove anything.

To see how it went:

```bash
axon jobs get <job_id>
axon jobs events <job_id>
```

If a job fails, this shows where, and what to do. Look before you start it again.

## For developers

GitHub, GitLab, Gitea and other Git servers share [the Git adapter](../../../crates/axon-adapters/src/git.rs).

- [Getting the files](../../../crates/axon-adapters/src/git/acquire.rs): HTTPS only, address and DNS are checked, no redirects, `--depth=1 --no-tags`, and no questions for a password.
- [Choosing the files](../../../crates/axon-adapters/src/git/discovery.rs): follows `.gitignore` and never follows links.
- [Issues, pull requests and releases](../../../crates/axon-adapters/src/git/vertical.rs): one document each, from GitHub's API.
- [What is stored with each file](../../../crates/axon-adapters/src/git/metadata.rs): where it comes from, not stars, topics or issue counts. See [the fields](../../reference/sources/metadata-payload.md) and [stored passages](../../reference/sources/vector-payload.md).

The steps after that are the same for every source, as in [the source pipeline](../../architecture/source-pipeline.md). Tests are next to the code: [adapter](../../../crates/axon-adapters/src/git_tests.rs), [clone](../../../crates/axon-adapters/src/git/acquire_tests.rs) and [single pages](../../../crates/axon-adapters/src/git/vertical_tests.rs). A change must also be tested for failing, canceling, removed files and hidden passwords.
