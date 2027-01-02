---
title: "Configuration"
created: 2026-04-04
updated: 2027-01-02
---

# Configuration

Axon has 2 files, both in `~/.axon`:

| File | What belongs there |
|---|---|
| `.env` | Addresses, tokens, passwords and how to sign in. **Keep it private** |
| `config.toml` | Everything else: how Axon searches, how many jobs run at once, logging and so on |

`axon setup init` makes both. To look at or change a setting:

```bash
axon config path
axon config list                                  # passwords are hidden
axon config set ask.chunk-limit 20
axon config get ask.chunk-limit
axon config unset ask.chunk-limit
```

`axon config set` puts names in capitals into `.env` and the others into `config.toml`.

This guide explains the settings people change most. Every setting is in the [list for config.toml](../reference/config/config-toml.md) and the [list of environment variables](../reference/config/env.md), which are made from the code.

## Which value wins

If a thing is set in several places, the first of these counts:

1. An option on the command line, such as `--collection`
2. An environment variable, also from `.env`
3. `config.toml`
4. The default

Restart `axon serve` after a change.

The addresses `QDRANT_URL`, `TEI_URL` and `AXON_CHROME_REMOTE_URL` don't work in `config.toml`. For a quick test, `--qdrant-url` and `--tei-url` work too.

## Names that no longer work

Axon stops with a message if it finds one of these, so that an old setting isn't ignored without you knowing. `axon setup config rewrite --dry-run` shows what it would clean up in `.env`.

| Old | Use this |
|---|---|
| `AXON_OPENAI_MODEL` | `AXON_SYNTHESIS_OPENAI_MODEL` |
| `AXON_MCP_EMBED_ALLOWED_ROOTS` | `AXON_SOURCE_LOCAL_ALLOWED_ROOTS` |
| `AXON_HNSW_EF_SEARCH_LEGACY` | `AXON_HNSW_EF_SEARCH`, or `hnsw-ef` in `[providers.vector]` |
| `qdrant-url`, `tei-url` and `chrome-remote-url` in `[services]` | `QDRANT_URL`, `TEI_URL` and `AXON_CHROME_REMOTE_URL` in `.env` |
| `backend` in `[ask]` | `backend` in `[providers.llm]`, or `AXON_LLM_BACKEND` |
| `ingest-lanes` and `embed-lanes` in `[pipeline]` | Nothing. `unified-worker-concurrency` sets how many jobs run at once |
| `max-pending-crawl-jobs`, `max-pending-embed-jobs`, `max-pending-extract-jobs` and `max-pending-ingest-jobs` in `[pipeline]` | Nothing. They never did anything |
| `crawl-job-concurrency-limit` in `[pipeline]`, or `AXON_CRAWL_JOB_CONCURRENCY_LIMIT` | `max-active-source-jobs`, or `AXON_SOURCE_JOB_CONCURRENCY_LIMIT`. It counts all sources, not only web pages, and the default is now 4 |
| `crawl-job-timeout-secs` in `[jobs]`, or `AXON_CRAWL_JOB_TIMEOUT_SECS` | Nothing. It never did anything |
| `axon.json` | `config.toml` |

## What is in `~/.axon`

```text
~/.axon/
├── config.toml
├── .env
├── jobs.db               jobs, sources, connections and memory
├── jobs.db-wal           belongs to jobs.db, as does jobs.db-shm
├── output/               texts of pages
├── logs/axon.log
├── artifacts/            large results
├── screenshots/
├── chrome-diagnostics/   only if you turn it on
├── qdrant/               Qdrant's data, when it runs in Docker
├── tei/                  TEI's model, when it runs in Docker
└── lab-auth/             who signed in, on a server
```

`AXON_DATA_DIR` picks another folder for Axon, and `AXON_HOME` for the programs in Docker. Set both to the same folder.

### If your data is in `~/.local/share/axon`

Older versions kept it there. Axon doesn't move it for you. Either keep it there with `AXON_DATA_DIR`, or move it: stop Axon, make a backup, copy the files to `~/.axon` without writing over what is there, and check `axon doctor` before you go on. See [backup and restore](../reference/operations/backup-restore.md).

<a id="environment-files"></a>

## The `.env` file

Axon uses the first of these that it can read:

1. The file named in `AXON_ENV_FILE`
2. `~/.axon/.env`
3. An `.env` in the folder of the program or the folder you are in, or one above them. This is for working on Axon

What is already set in your environment stays as it is.

**If the file in `AXON_ENV_FILE` is missing or broken, Axon takes the next one.** Check with `axon config path`. `~/.axon/.env` must be a real file that only you can read, not a link.

To make the file by hand:

```bash
mkdir -m 700 -p ~/.axon
test -e ~/.axon/.env || cp .env.example ~/.axon/.env
chmod 600 ~/.axon/.env
```

`axon setup init` adds what is missing and never removes anything.

<a id="axonconfigtoml"></a>

## The `config.toml` file

[`config.example.toml`](../../config.example.toml) has the settings people use, with an explanation and the environment variable for each. To start from it:

```bash
mkdir -m 700 -p ~/.axon
test -e ~/.axon/config.toml || cp config.example.toml ~/.axon/config.toml
chmod 600 ~/.axon/config.toml
```

`AXON_CONFIG_PATH` picks another file.

It has these parts: `server`, `sources`, `pipeline`, `jobs`, `providers`, `retrieval`, `ask`, `crawl`, `watch`, `memory`, `graph`, `artifacts`, `prune`, `observability` and `security`. Axon stops with a message if it finds a part it doesn't know.

If you build Axon without its web page, set `allow-fallback-web-assets = true` in `[server]`.

## Where commands run

Commands and the MCP server do their work right where you start them, and talk to Qdrant and TEI themselves. The command line never sends its work to another Axon. `AXON_SERVER_URL`, `AXON_LOCAL_MODE`, `AXON_SERVER_INSECURE` and `--local` are gone since version 5.

Other programs can reach Axon over the network when `axon serve` runs: the REST API at `/v1` and MCP at `/mcp`, with the token from `AXON_HTTP_TOKEN`.

## Settings you need

| Setting | What it is |
|---|---|
| `QDRANT_URL` | Address of Qdrant |
| `TEI_URL` | Address of TEI |

If you start them with Axon's own Docker files, `axon setup init` has already set both. Names from Docker work outside of it too, because Axon turns them into addresses on your machine.

## The server

| Setting | Default | What it does |
|---|---|---|
| `AXON_HTTP_HOST` | `127.0.0.1` | Where Axon listens. For anything but your own machine, you need a token or Google sign-in |
| `AXON_HTTP_PORT` | `8001` | The port |
| `AXON_HTTP_PUBLISH` | `8001` | The port when Axon runs in Docker. Only a number. It is always open only on your own machine |
| `AXON_SQLITE_PATH` | `~/.axon/jobs.db` | Where the jobs are |

The web page has a password of its own, in `~/.axon/panel-password`.

## Jobs

A job needs something that works on it. With `--wait true`, the command does it itself. Without, Axon uses a running `axon serve`, or starts a worker in the background. A job ID only means that the job is waiting. Look with `axon jobs get <job_id>`.

How many run at once is in `[pipeline]`, and when a job counts as stuck is in `[jobs]`. More in [jobs](../reference/runtime/jobs.md).

<a id="llm-runtime"></a>

## Which AI writes the answers

Gemini CLI is the default. For a service like OpenAI's, or your own llama.cpp:

```bash
AXON_LLM_BACKEND=openai-compat
AXON_OPENAI_BASE_URL=http://127.0.0.1:8080/v1
AXON_SYNTHESIS_OPENAI_MODEL=your-model
```

| Setting | Default | What it does |
|---|---|---|
| `AXON_LLM_BACKEND` | `gemini-headless` | `gemini-headless`, `openai-compat` or `codex-app-server` |
| `AXON_LLM_COMPLETION_CONCURRENCY` | `4` | How many answers are written at once |
| `AXON_LLM_COMPLETION_TIMEOUT_SECS` | `300` | How long one may take |

**Gemini CLI**

| Setting | Default | What it does |
|---|---|---|
| `AXON_SYNTHESIS_HEADLESS_GEMINI_MODEL` | Gemini CLI's own | Model for answers. The old name `AXON_HEADLESS_GEMINI_MODEL` still works |
| `AXON_CHAT_HEADLESS_GEMINI_MODEL` | same as for answers | Model for `axon chat` |
| `AXON_HEADLESS_GEMINI_CMD` | `gemini` | The program |
| `AXON_HEADLESS_GEMINI_HOME` | your home folder | Where Gemini CLI is signed in |

**A service like OpenAI's**

| Setting | Default | What it does |
|---|---|---|
| `AXON_OPENAI_BASE_URL` | none | The address, without `/chat/completions` |
| `AXON_SYNTHESIS_OPENAI_MODEL` | none | Model for answers. You must set it |
| `AXON_CHAT_OPENAI_MODEL` | same as for answers | Model for `axon chat` |
| `AXON_OPENAI_API_KEY` | none | The key, if the service wants one |

**Codex**

| Setting | Default | What it does |
|---|---|---|
| `AXON_SYNTHESIS_CODEX_MODEL` | Codex's own | Model for answers. The old name `AXON_CODEX_MODEL` still works |
| `AXON_CODEX_CMD` | `codex` | The program. With [Codex control](codex-control.md), this must be a full path |
| `AXON_CODEX_HOME` | none | Where Codex is signed in. Axon uses a copy without your hooks, MCP servers and skills |
| `AXON_CODEX_COMPLETION_CONCURRENCY` | `1` | How many answers Codex writes at once |

The Codex paths are for Axon running on the machine itself. In Docker they are emptied.

The models can also be set in `[providers.llm]` in `config.toml`.

## TEI

These are for TEI in Docker, and belong in `.env`:

| Setting | Default | What it does |
|---|---|---|
| `TEI_HTTP_PORT` | `52000` | The port |
| `TEI_EMBEDDING_MODEL` | `Qwen/Qwen3-Embedding-0.6B` | The model. If you change it, everything has to be read again into a new collection |
| `TEI_POOLING` | `last-token` | Has to fit the model |
| `TEI_MAX_CONCURRENT_REQUESTS` | `512` | Requests at once |
| `TEI_MAX_BATCH_TOKENS` | `196608` | How much text at once. It fits an RTX 4070. `245760` was too much for it |
| `TEI_MAX_BATCH_REQUESTS` | `512` | Texts at once |
| `TEI_SERVER_MAX_CLIENT_BATCH_SIZE` | `128` | Texts in one request |
| `TEI_TOKENIZATION_WORKERS` | `20` | Processor threads that prepare text |
| `HF_TOKEN` | none | For models that need an account at Hugging Face |

What Axon sends at once is in `[providers.embedding]`, and how it splits text in `[pipeline.chunking]`.

## Searching the web

| Setting | Default | What it does |
|---|---|---|
| `AXON_SEARXNG_URL` | none | Address of your SearXNG. It must allow the `json` format in its `settings.yml` |
| `TAVILY_API_KEY` | none | Used if there is no SearXNG |
| `AXON_RESEARCH_FULL_CONTENT` | `true` | `research` reads whole pages. `false` uses only the short texts from the search, which is faster |

<a id="ingest-credentials"></a>

## Keys for sources

| Setting | What it is for |
|---|---|
| `GITHUB_TOKEN` | GitHub: private repositories and many requests |
| `GITLAB_TOKEN` | GitLab, the same |
| `GITEA_TOKEN` | Gitea and Forgejo, the same |
| `REDDIT_CLIENT_ID` and `REDDIT_CLIENT_SECRET` | Reddit. You need both |

## Chrome

| Setting | Default | What it does |
|---|---|---|
| `AXON_CHROME_REMOTE_URL` | `http://axon-chrome:6000` | Address of Chrome. Don't set the old `CHROME_URL` |
| `AXON_CHROME_PROXY` | none | A proxy for Chrome |
| `AXON_CHROME_USER_AGENT` | none | The name Chrome gives to sites |
| `AXON_CHROME_DIAGNOSTICS` | `false` | Keep files that help find problems with pages |
| `AXON_CHROME_DIAGNOSTICS_DIR` | `~/.axon/chrome-diagnostics` | Where they go |
| `AXON_CHROME_DIAGNOSTICS_EVENTS` | `false` | Also keep the list of events |
| `AXON_CHROME_DIAGNOSTICS_SCREENSHOT` | `false` | Also keep pictures |

`remote-local-policy` in `[providers.render]` lets a Chrome that supports it filter pages itself. It is only for reading sites, not for `axon screenshot`, and other kinds of Chrome may refuse it.

## Reading sites

How to be gentle with a site is in [web pages](web-crawls.md#be-gentle-with-a-site).

### Let Axon find its own speed

`[crawl.adaptive-concurrency]` is off by default and works only in `config.toml`. When it is on, Axon reads more pages at once while all goes well, and about half as many when a site says it is too busy (`429` or an error from `500` on). Pages that are already on their way still finish.

It counts only for the main part of reading a site, not for its sitemap afterwards or for `axon screenshot`. Use it together with a limit, such as `respect-robots`, `delay-ms`, `max-pages` or `url-whitelist`. Axon warns you if there is none.

### Sites Axon knows, and sites that block

| Setting | Default | What it does |
|---|---|---|
| `AXON_ENABLE_VERTICALS` | `true` | Pick out the useful parts on well-known sites such as GitHub, PyPI and Reddit |
| `AXON_AUTO_DISPATCH_SKIP` | none | Names of such sites to treat like any other, with commas |
| `AXON_VERTICAL_CACHE_TTL_<NAME>` | GitHub 1 day, Hacker News 6 hours, Reddit 1 hour | How many seconds to reuse what was read, for example `AXON_VERTICAL_CACHE_TTL_GITHUB=43200` |
| `AXON_CHALLENGE_WARMUP` | `true` | Try again with cookies when a site thinks Axon is a bot |
| `AXON_ANTIBOT_MAX_BODY_SCAN_BYTES` | `150000` | How much of a page to check for such a block |
| `AXON_STRUCTURED_DATA_MAX_BYTES` | `65536` | How much of a page's own structured data to keep |
| `AXON_LADDER_STRATEGY1_THRESHOLD` | `30` | If fewer words are found, look for the text in a second way |
| `AXON_LADDER_STRATEGY2_THRESHOLD` | `200` | If there are still fewer, look in a third way |
| `AXON_LADDER_BODY_MULTIPLIER` | `2.0` | Use the whole page only if it has this many times more words |
| `AXON_EXCLUDE_PATH_PREFIX` | other languages | Parts of a site to leave out. `none` leaves out nothing |

## Searching and asking

Whether Axon also searches for exact words is `hybrid-enabled` in `[providers.vector]`. How many passages it looks at is in `[retrieval]`.

For `axon ask`, in `[ask]`:

| In `config.toml` | Environment variable | Default | What it does |
|---|---|---|---|
| `max-context-chars` | `AXON_ASK_MAX_CONTEXT_CHARS` | by model | How much text the AI gets (20,000 to 1,000,000 characters) |
| `candidate-limit` | `AXON_ASK_CANDIDATE_LIMIT` | by model | How many passages are looked at (8 to 300) |
| `chunk-limit` | `AXON_ASK_CHUNK_LIMIT` | by model | How many the AI gets (3 to 64) |
| `min-relevance-score` | `AXON_ASK_MIN_RELEVANCE_SCORE` | `0.45` | Passages below are dropped. Only when Axon searches by meaning alone |
| `authoritative-domains` | `AXON_ASK_AUTHORITATIVE_DOMAINS` | none | Sites you trust more |
| `authoritative-boost` | `AXON_ASK_AUTHORITATIVE_BOOST` | `0.0` | How much more (0 to 0.5) |
| `min-citations-nontrivial` | `AXON_ASK_MIN_CITATIONS_NONTRIVIAL` | `2` | How many sources an answer needs (1 to 5), unless the question is simple |

"By model" means:

| Model | Characters | Passages looked at | Passages used |
|---|---|---|---|
| Large, such as Gemini | 1,000,000 | 250 | 50 |
| GPT and Codex | 400,000 | 150 | 28 |
| Gemma on your machine | 128,000 | 120 | 20 |
| Any other | 40,000 | 60 | 10 |

`full-docs`, `backfill-chunks`, `doc-fetch-concurrency` and `doc-chunk-limit` are still accepted but no longer do anything.

`[ask.cache]` keeps whole documents in memory for up to 300 seconds. It is off by default and only helps programs that keep running, such as `axon serve`. While it is on, Axon doesn't write memory to disk if it crashes, because that could hold your texts.

<a id="mcp-server"></a>

## MCP and signing in

| Setting | Default | What it does |
|---|---|---|
| `AXON_HTTP_TOKEN` | made by `axon setup init` | The token for `/v1` and `/mcp`, as `Authorization: Bearer` or `x-api-key` |
| `AXON_AUTH_MODE` | `bearer` | `oauth` turns on signing in with Google |
| `AXON_PUBLIC_URL` | none | Axon's address on the internet, such as `https://axon.example.com`. For Google sign-in |
| `AXON_GOOGLE_CLIENT_ID` and `AXON_GOOGLE_CLIENT_SECRET` | none | From Google. For Google sign-in |
| `AXON_AUTH_ADMIN_EMAIL` | none | The account that may do everything |
| `AXON_ALLOWED_REDIRECT_URIS` | Claude's | More addresses that apps may return to after signing in, with commas |
| `AXON_ALLOWED_ORIGINS` | none | Web pages that may use Axon from a browser, with commas |
| `AXON_MCP_TRANSPORT` | by command | `stdio`, `http` or `both` |
| `AXON_MCP_TOOL_PROJECTION` | `legacy` | `legacy` is one tool, `atomic` a tool for each thing, `both` is both. The old name `AXON_MCP_PROJECTION` still works |
| `AXON_MCP_ARTIFACT_DIR` | `~/.axon/artifacts` | Where large answers are kept |
| `AXON_INLINE_BYTES_THRESHOLD` | `8192` | Smaller answers are given directly. `0` turns this off |
| `AXON_TASK_RESULT_WAIT_TIMEOUT_SECS` | `300` | How long an app may wait for a result |

### Let apps read folders on the server

Nobody can read the server's folders over the network until you allow it:

| Setting | Default | What it does |
|---|---|---|
| `AXON_SOURCE_LOCAL_ALLOWED_ROOTS` | none | Folders that may be read, with commas |
| `AXON_CODE_SEARCH_ALLOWED_ROOTS` | none | Folders that `code_search` may be used in, with commas or colons. Not `/` or your home folder |
| `AXON_MCP_EMBED_MAX_LOCAL_BYTES` | `10485760` | Largest file |
| `AXON_MCP_EMBED_MAX_LOCAL_DEPTH` | `16` | How many folders deep |
| `AXON_MCP_EMBED_MAX_LOCAL_ENTRIES` | `10000` | How many files and folders |

For example, a folder made only for this:

```bash
AXON_SOURCE_LOCAL_ALLOWED_ROOTS=/srv/axon-index/current
```

To be safe:

- **Allow one folder that is there only for this, and mount it read-only.** Not a whole disk, your projects or `/proc`.
- The folder and the ones above it must belong to root, and Axon's own user must not be able to change them.
- The folder must exist, be given as a full path, and not be a link. Axon follows no links in it, and no other disks mounted in it, not even if a request asks for that with `follow_symlinks`.
- To change the contents, prepare a new folder and rename it, while no job is reading.

Axon checks this when a request comes in and again when the job starts. A path that doesn't exist is an error.

## Sending finds to Depot

| Setting | What it is |
|---|---|
| `AXON_ARTIFACT_CANDIDATE_DEPOT_URL` | Depot's address. `https`, or `http` on your own machine |
| `AXON_ARTIFACT_CANDIDATE_DEPOT_TOKEN` | A Depot token with the permission `skills:write` |

Set both or neither. With only one, or a wrong one, Axon doesn't start, so that you notice.

## Output and logs

Every command takes these options:

- `--color` and `--motion`: `auto`, `always` or `never`
- `-v` for more detail, `-vv` for everything
- `--quiet` for only the result and errors
- `--json` for other programs

| Setting | Default | What it does |
|---|---|---|
| `RUST_LOG` | `info` | How much goes into the log |
| `AXON_LOG_PATH` | `~/.axon/logs/axon.log` | Where the log is |
| `AXON_LOG_MAX_BYTES` | `10485760` | Start a new log file at this size. `0` never does |
| `AXON_LOG_MAX_FILES` | `3` | How many old ones to keep |
| `AXON_LOG_FULL_QUERIES` | off | Write whole questions into the log, not only the start |
| `AXON_OUTPUT_DIR` | `~/.axon/output` | Where files go |
| `NO_COLOR` | none | Any value turns colors off. `FORCE_COLOR` turns them on |
| `AXON_NO_WIPE` | none | Never empty the cache |
| `AXON_DOMAINS_DETAILED` | none | `axon domains` shows more |
| `AXON_SOURCES_FACET_LIMIT` | `100000` | How many addresses `axon sources` counts |
| `AXON_SOURCES_DOMAIN_LIMIT` | `10000` | How many `axon sources --domain <host> --all` lists |
| `AXON_DOMAINS_FACET_LIMIT` | `100000` | How many `axon domains` counts |

## Other settings

| Setting | Default | What it does |
|---|---|---|
| `AXON_COLLECTION` | `axon` | The collection in Qdrant. `QDRANT_COLLECTION` is its old name |
| `AXON_SUGGEST_BASE_URL_LIMIT` | `250` | How many sites `axon suggest` looks at (10 to 5,000) |
| `AXON_SUGGEST_EXISTING_URL_LIMIT` | `500` | How many pages you already have it considers (0 to 5,000) |
| `AXON_ENDPOINT_BUNDLE_CONCURRENCY` | `8` | For `axon endpoints`: scripts read at once |
| `AXON_ENDPOINT_CHROME_CONCURRENCY` | `1` | Pages in Chrome at once |
| `AXON_ENDPOINT_VERIFY_CONCURRENCY` | `16` | Addresses checked at once |
| `AXON_TEST_QDRANT_URL` | `http://127.0.0.1:53335` | Qdrant for Axon's own tests |

`AXON_CODE_SEARCH_FRESHNESS_TTL_SECS`, `AXON_CODE_SEARCH_REINDEX_TIMEOUT_SECS`, `AXON_CODE_SEARCH_MAX_FILE_BYTES` and `AXON_CODE_SEARCH_CHANGED_FILE_BATCH_SIZE` are still accepted but do nothing. To update what `code_search` finds, read the folder again.

## For developers: adding or changing a setting

1. Change how it is read, its default and its entry in the settings list, and make sure something really uses it. Test the option, the variable, the file, the default and a wrong value.
2. Update `.env.example` or `config.example.toml`, without real passwords. Say so if a name changes or goes away.
3. Run `cargo xtask generated-contracts refresh`, look at what changed, and run `cargo xtask generated-contracts check`.
4. Update this guide if people need to know.
