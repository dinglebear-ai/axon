# axon

This plugin teaches Claude Code how to use Axon: read web pages and other sources, search them, and answer questions with sources.

It doesn't install Axon, and it needs the [install-axon](../install-axon/README.md) plugin for the connection.

## Install

If you don't have Axon yet, let your AI app help:

```bash
npx skills add dinglebear-ai/axon --skill install-axon
```

Then type `$install-axon`.

If you have a copy of this repository, install both plugins from it:

```bash
claude plugin install <path>/plugins/install-axon
claude plugin install <path>/plugins/axon
```

`install-axon` asks for 2 things:

- **The address of your server**, `http://localhost:8001` unless you changed it
- **The token**, `AXON_HTTP_TOKEN` from `~/.axon/.env`. Leave it empty only if Axon runs on the same machine without one

Everything else is set on the server, in `~/.axon/.env` and `~/.axon/config.toml`. See [configuration](../../docs/guides/configuration.md).

## What is in it

| | What it does |
|---|---|
| `using-axon` | Skill: how to use Axon, through MCP or the command line |
| `axon-snippets` | Skill: 24 ready-made tasks, such as market research or checking a site, for Labby's Code Mode. Save one with `labby snippet add` |
| `researcher` | Agent: looks for sources, reads them and writes an answer, when Axon doesn't know enough yet |

`axon-download` saves one page. Axon can't save a whole site so that you can browse it offline with its pictures.

## Nothing runs by itself

Nothing starts when you open a chat, and your sessions aren't read. If you want to:

```bash
axon setup plugin-hook   # is Axon ready? It changes nothing
axon memory context      # memories for the Git project you are in
axon sessions            # read your AI sessions
```

## The MCP tool

Axon is one tool, `axon`. Its `action` says what to do:

```json
{ "action": "doctor" }
{ "action": "scrape", "url": "https://example.com" }
{ "action": "ask", "query": "How does axon handle pages that need JavaScript?" }
{ "action": "jobs", "subaction": "get", "job_id": "<uuid>" }
```

It answers like this:

```json
{ "ok": true, "action": "...", "subaction": "...", "data": { } }
```

Large answers are kept on the server, and you get a short summary with a way to fetch the rest. `using-axon` has the full list of actions.

## Files

```text
plugins/axon/
├── .claude-plugin/plugin.json   what Claude Code reads first
├── agents/researcher.md
├── skills/using-axon/
├── skills/axon-snippets/        24 tasks in snippets/
├── references/                  for people who write tasks. rag-synthesize is the
│                                text that tells the AI how to answer axon ask
├── examples/
└── scripts/
```

What changed is in the [changelog](CHANGELOG.md).
