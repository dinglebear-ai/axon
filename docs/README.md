# Axon documentation

Axon reads web pages, code, packages, videos and your AI chats, and answers your questions about them. The [README](../README.md) shows what it can do and how to install it.

## Start here

1. [Getting started](guides/getting-started.md): build Axon and get it running
2. [Quickstart](guides/quickstart.md): your first answer
3. [Configuration](guides/configuration.md): all settings

## Using Axon

| Guide | What it is about |
|---|---|
| [Ask, query, retrieve and search](guides/ask-query-retrieve-search.md) | Which command to use when |
| [More about axon ask](guides/ask-rag.md) | Follow-up questions, and why you got an answer |
| [Web pages](guides/web-crawls.md) | Sites, PDFs, and being gentle |
| [Local folders and files](guides/local-sources.md) | What is read and what is left out |
| [Repositories, Reddit, YouTube and sessions](guides/ingest/ingest.md) | One guide for each |
| [Packages](guides/package-registries.md) | npm, PyPI, crates.io and Docker Hub |
| [AI sessions](guides/sessions.md) | Your chats with Claude, Codex and Gemini CLI |
| [Command-line tools](guides/cli-tool-sources.md) and [MCP tools](guides/mcp-tool-sources.md) | For apps with a special permission |
| [Reading sources again](guides/reindexing.md) | After changes, updates or a new model |
| [Connecting AI apps](reference/mcp/connect.md) | Claude, Codex and others |

## Running Axon on a server

| Guide | What it is about |
|---|---|
| [systemd](../deploy/systemd/README.md) | On the machine itself |
| [Incus](../deploy/incus/README.md) | In a container |
| [Deployment](operations/deployment.md) | Updates, backups and going back |
| [Everyday work](operations/operations.md) | What to do when something is wrong |
| [Security](operations/security.md) and [signing in](operations/auth/) | Before you open it to others |
| [Speed](operations/performance.md) | Settings and measurements |

## Looking things up

| Page | What is in it |
|---|---|
| [reference/actions/](reference/actions/) | Every command, one page each |
| [reference/mcp/](reference/mcp/) | Everything about MCP |
| [reference/http-api.md](reference/http-api.md) | The REST API |
| [reference/api-parity.md](reference/api-parity.md) | What is there in the command line, MCP and the REST API |
| [reference/endpoints.md](reference/endpoints.md) | How `axon endpoints` finds the API of a site |
| [reference/shell-completions.md](reference/shell-completions.md) | Completing commands with the Tab key |
| [reference/cargo-features.md](reference/cargo-features.md) | Options for building Axon |
| [reference/spider-feature-flags.md](reference/spider-feature-flags.md) | Options of Spider, which reads web pages |
| [reference/job-lifecycle.md](reference/job-lifecycle.md) | The states of a job |
| [reference/inventory.md](reference/inventory.md) | All parts and commands |
| [reference/qdrant-payload-schema.md](reference/qdrant-payload-schema.md) | What is stored with each passage |
| [reference/config/runtime-keys.md](reference/config/runtime-keys.md) | Every name in `config.toml`, made from the code |
| [reference/env-matrix.md](reference/env-matrix.md) | Old environment variables. Not for today's settings |

## How Axon is built

| Page | What is in it |
|---|---|
| [architecture/overview.md](architecture/overview.md) | How the parts work together |
| [architecture/stack/](architecture/stack/) | What Axon is built with, and what you need to build it |
| [architecture/specs/](architecture/specs/) | Designs of single features |
| [pipeline-unification/](pipeline-unification/README.md) | The design of how every source is handled. It is built |

## Working on Axon

| Page | What is in it |
|---|---|
| [guides/context-injection.md](guides/context-injection.md) | How `axon ask` picks its passages |
| [guides/codex-control.md](guides/codex-control.md) | Codex in the desktop app |
| [development/contributing.md](development/contributing.md) | How to build, and the rules for the code |
| [development/documentation.md](development/documentation.md) | How to change documentation |
| [development/testing.md](development/testing.md) | Tests |
| [development/release-checklist.md](development/release-checklist.md) | What to check before a release |
| [development/feature-delivery-framework.md](development/feature-delivery-framework.md) | From an idea to a release |
| [development/desktop-palette-testing.md](development/desktop-palette-testing.md) | Testing the desktop app |
| [development/adding-source.md](development/adding-source.md) | Adding a new kind of source, step by step |
| [development/adding-source-adapter.md](development/adding-source-adapter.md) | The part that fetches a source |
| [development/adding-parser.md](development/adding-parser.md) | The part that understands a format |
| [development/adding-provider.md](development/adding-provider.md) | Adding a helper program |
| [development/adding-vector-store.md](development/adding-vector-store.md) | Adding another database for passages |
| [development/adding-rest-route.md](development/adding-rest-route.md) | Adding to the REST API |
| [development/adding-mcp-action.md](development/adding-mcp-action.md) | Adding to MCP |
| [development/repo/](development/repo/) | Folders, rules, tasks and scripts |

## Older notes

These are records from a certain day. Nobody keeps them up to date.

- [sessions/](sessions/): what was done in a work session
- [reports/](reports/): reviews and analyses
- [plans/](plans/): plans. Finished ones are in `plans/complete/`
- [superpowers/](superpowers/): more plans and designs
- [perf/](perf/): speed measurements
- [archive/](archive/): parts that are gone. Please don't change these
- [eval/](eval/): questions and data for testing answers
