---
title: "Quickstart"
created: 2026-07-15
updated: 2027-01-02
---

# Quickstart

This takes you from a running Axon to your first answer. If you don't have Axon yet, start with [getting started](getting-started.md).

## 1. Check that everything runs

```bash
axon doctor
```

It tells you whether Axon reaches the programs it needs.

## 2. Give it something to read

```bash
axon https://example.com/docs --wait true
axon ./my-project --wait true
```

The first line reads a whole site, the second a folder. `--wait true` waits until it is done.

For a single page:

```bash
axon scrape https://example.com/page
```

It shows you the text and also keeps it, so that you can search it later.

## 3. Ask about it

```bash
axon ask "what changed in this source?"
```

You get an answer with its sources.

## Where to go next

- [Ask, query, retrieve and search](ask-query-retrieve-search.md): which command to use when
- [Web pages](web-crawls.md), [local folders](local-sources.md), [GitHub](github-repos.md), [packages](package-registries.md) and [AI sessions](sessions.md): what Axon can read
- [Configuration](configuration.md): all settings
