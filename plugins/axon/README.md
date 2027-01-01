# axon

Spider-powered self-hosted RAG engine — scrape, map, extract, crawl, embed, and query indexed content via the MCP `axon` tool or the `axon` CLI.

Source acquisition uses the canonical `source` action. `scrape`, `crawl`,
`embed`, and `ingest` remain supported focused projections over that same
pipeline; lifecycle management belongs to the unified `jobs` action.

Backed by Qdrant (hybrid dense + BM42 sparse + RRF), TEI for embeddings, optional Chrome (headless) for JS-heavy sites, and a configurable LLM backend for `ask`, `research`, and extract fallback. Gemini headless is the default; OpenAI-compatible endpoints such as llama.cpp are supported with `AXON_LLM_BACKEND=openai-compat`.

## Installation

The first-class guided bootstrap is:

```bash
npx skills add dinglebear-ai/axon --skill install-axon
```

Then invoke `$install-axon`. It drives Axon's canonical binary/setup/deployment surfaces and can configure the full client plugin after the server is healthy.

To install the two Claude plugins from a checkout:

```bash
claude plugin install <path>/plugins/install-axon
claude plugin install <path>/plugins/axon
```

Codex also has native manifests for both plugins. The usage plugin is skills-only
and does not create a duplicate connection. The Codex installer plugin registers
a local HTTP MCP connection to `http://localhost:8001/mcp`, using the caller's
`AXON_HTTP_TOKEN` environment variable; for a remote or OAuth service use the
plugin-scoped Codex MCP configuration described in [MCP connections](../../docs/reference/mcp/connect.md).
Plugin installation does not deploy the server.

The installer plugin manifest declares a minimal `userConfig` block. Claude Code prompts
only for connection details for an already-running Axon server.

The current plugin prompt surface is intentionally small:

- `server_url` — base URL for a running `axon serve` instance, defaulting to `http://localhost:8001`.
- `api_token` — bearer token sent to `${server_url}/mcp`; leave empty only for loopback/unauthenticated development instances.

Search providers, ingest credentials, Qdrant, TEI, Chrome, embedding, and LLM backend settings live in the shared Axon host configuration (`~/.axon/.env` and `~/.axon/config.toml`), not in plugin prompts.

**The plugin registers no Claude hooks.** The former `SessionStart` /
`ConfigChange` hooks were removed on 2026-07-27, so nothing runs automatically
when a session starts. The helper scripts remain in `scripts/` and can be
invoked directly, or use the equivalent CLI commands:

```bash
axon setup plugin-hook   # probe-only readiness check; never deploys
axon memory context      # recall memories for the current git project
```

To provision the stack for the first time, run `axon setup` or `axon compose up` on the host directly.

The installer plugin `.mcp.json` uses HTTP transport and connects Claude Code to
`${user_config.server_url}/mcp` with the configured bearer token. Supported
production runtimes are bare-metal systemd and native systemd inside Incus.
Docker Compose is limited to local/reference infrastructure; see the root
deployment documentation and `deploy/systemd/README.md`.

### Session Memory and Auto-Ingest

Memory recall is now explicit — run `axon memory context` yourself (or via
`scripts/session-start-memory-context.sh`) to print compact recall for the
current git project. Nothing scans or ingests transcript files automatically at
session startup. Index transcripts with `axon sessions` or with explicit
`session:<provider>:<path>` selectors through the unified source pipeline; the
old prepared-session watcher service is not part of the plugin surface.

`~/.axon` is the canonical appdata root for plugin deployments too. Keep `~/.axon/.env`, `~/.axon/config.toml`, jobs, artifacts, output, logs, and service data there.

## MCP Server

The Axon MCP server exposes a single `axon` tool. Hosts generate the concrete
tool name, so use the current environment's generated name. Requests are routed
by `action` plus an optional `subaction` for lifecycle families.

```json
{ "action": "doctor" }
{ "action": "scrape", "url": "https://example.com" }
{ "action": "ask", "query": "How does axon handle Chrome auto-switching?" }
{ "action": "jobs", "subaction": "get", "job_id": "<uuid>" }
```

Response envelope:

```json
{ "ok": true, "action": "...", "subaction": "...", "data": { ... } }
```

Default `response_mode: "path"` writes large outputs under the configured Axon appdata root (default `~/.axon/artifacts`) and returns a compact `shape` summary plus an artifact pointer. See the `using-axon` skill for the full action map.

## Skills

The usage plugin ships two skills under `skills/`: `using-axon` and
`axon-snippets`. The installer plugin ships `install-axon`. The 24
task-specific workflows are bundled as Labby Code Mode snippet sources under
`axon-snippets/snippets/` and can be saved with `labby snippet add`.
Every shipped skill includes `agents/openai.yaml` metadata.

| Skill | Purpose |
|-------|---------|
| `install-axon` (separate plugin) | Install, secure, deploy, connect, and verify an Axon runtime. |
| `using-axon` | Unified usage guide for the single `axon` MCP/CLI surface. |
| `axon-snippets` | Catalog and instructions for 24 checked-in Labby Code Mode snippets bundled under `skills/axon-snippets/snippets/`. |

The `axon-download` snippet captures one page. `using-axon` documents the
composed `scrape`, `crawl --output-dir`, and `screenshot` workflows. Axon does
not expose a single offline-site mirroring command that rewrites linked assets
for fully browsable local copies.

The runtime RAG synthesis prompt is stored under
`references/rag-synthesize/SKILL.md` and embedded into `ask` synthesis at compile
time. It is intentionally not exposed as a user-invocable plugin skill.

## Agents

- `researcher` — autonomous discover → fetch → embed → synthesize pipeline. Invoked when the index lacks coverage on a topic and the user wants a grounded, cited answer.

## Layout

```
plugins/axon/
├── README.md                  — this file
├── CHANGELOG.md
├── .claude-plugin/
│   └── plugin.json            — plugin manifest and userConfig
├── agents/
│   └── researcher.md
├── examples/
│   └── workflow-output-templates.md
├── references/
│   ├── capture-recipes.md
│   ├── workflow-authoring.md
│   └── rag-synthesize/
│       ├── SKILL.md          — runtime RAG synthesis prompt
│       └── example-response.md
├── scripts/
│   ├── plugin-setup.sh
│   └── session-start-memory-context.sh
└── skills/
    ├── using-axon/
    │   ├── SKILL.md          — meta-skill
    │   └── agents/openai.yaml
    └── axon-snippets/
        ├── SKILL.md          — snippet catalog and installation guide
        └── snippets/         — 24 Labby Code Mode sources
```
