![Axon](https://raw.githubusercontent.com/dinglebear-ai/axon/main/assets/brand/banner.png)

# Axon

Axon reads web pages, whole sites, code, packages, videos and your AI chats, and answers your questions about them. Every answer says where it comes from.

Version: 7.5.11

It runs on your own hardware. You can use it from the command line, from AI apps such as Claude and Codex, from a web page, or from your own scripts.

## What you can do with it

- **Give it something to read.** One command takes a web page, a documentation site, a Git repository, a package, a subreddit, a YouTube video, a folder on your disk or your past AI sessions.
- **Ask about it.** `axon ask` finds the right passages and lets an AI write an answer, with the sources next to it.
- **Search it.** `axon query` shows you the passages themselves, found by meaning and by exact words.
- **Keep it fresh.** Axon can check a source every day and read only what changed.
- **Look things up on the web.** Search, read several pages and get a summary.
- **Use it in your AI app.** Axon is an MCP server, a program that gives an AI app new tools, so Claude or Codex can read and search for you.
- **Remember things.** Save facts and decisions, and find them again later.

## Contents

- [What you need](#what-you-need)
- [Install it](#install-it)
- [Quick start](#quick-start)
- [What it can read](#sources-and-scopes)
- [Ask and search](#retrieval-and-analysis)
- [Use it in your AI app](#mcp)
- [Jobs, schedules and deleting](#jobs-watches-and-cleanup)
- [Memory](#memory)
- [Settings](#configuration-home-and-setup)
- [Run it as a server](#deploy)
- [Web page and REST API](#http-api-and-surfaces)
- [When something doesn't work](#troubleshooting)
- [How Axon works](#the-unified-source-pipeline)
- [Work on Axon](#development)
- [More documentation](#documentation)
- [License](#license)

## What you need

- **A Linux or Windows machine** (x86_64).
- **3 helper programs**, which Axon starts for you in Docker or finds at an address you give it:
  - **Qdrant** stores what Axon read, so that it can be found again.
  - **TEI** (Text Embeddings Inference) turns text into numbers that can be compared by meaning. It is fast on an NVIDIA graphics card. Axon is tested with an RTX 4070.
  - **Chrome** opens pages that need JavaScript.
- **An AI to write answers.** Gemini CLI is the default. Codex, or any service that works like OpenAI's, is fine too. You need this only for commands that write text, such as `ask` and `research`.

Axon keeps its own data in SQLite and needs no other database.

## Install it

### Let your AI app help

```bash
npx skills add dinglebear-ai/axon --skill install-axon
```

Start a new chat and type `$install-axon`. It walks you through installing, running, signing in and connecting your AI apps.

### Download it

There are ready-made programs for Linux and Windows on Intel and AMD processors. On a Mac, or on Linux with an ARM processor, [build it yourself](#build-it-yourself).

To be safe, the installer only accepts a download that is signed with Axon's own key. The public half of that key is in [`security/axon-release.minisign.pub`](security/axon-release.minisign.pub) and in [`SECURITY.md`](SECURITY.md). Never use a key that you found next to the download.

Below, replace each `vX.Y.Z` with a version from the [releases page](https://github.com/dinglebear-ai/axon/releases). It has to be `v7.5.11` or newer, because older releases aren't signed.

<details>
<summary>Linux</summary>

You need `curl`, `sha256sum`, `tar`, `install` and `minisign` 0.11 or newer, a program that checks signatures.

```bash
curl -fLO https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.sh
curl -fLO https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.sh.sha256
curl -fLO https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.sh.minisig
sha256sum --check install.sh.sha256
export AXON_UPDATE_MINISIGN_PUBKEY='RWT3NloIAzUfxeEjM1VmR1WDX7mgDRwcLW+YG2PeSbuir58UW+afCsbJ'
minisign -V -P "$AXON_UPDATE_MINISIGN_PUBKEY" -m install.sh -x install.sh.minisig
AXON_VERSION=vX.Y.Z sh ./install.sh
```

The installer checks the signature and the checksum of Axon and puts it in `~/.local/bin/axon`. Use a fixed version as shown. Don't pipe a script from `main` into your shell.

These settings change what it does. Put them in front of `sh ./install.sh`:

| Setting | What it does |
|---|---|
| `AXON_INSTALL_DRY_RUN=1` | Only shows what would happen |
| `AXON_INSTALL_PREFIX=/opt/axon` | Installs somewhere else |
| `AXON_VERSION=vX.Y.Z` | Installs this version |
| `AXON_INSTALL_SKIP_SETUP=1` | Doesn't start `axon setup` afterwards |
| `AXON_INSTALL_METHOD=build` | Builds from your copy of the source, without a download or a key |

</details>

<details>
<summary>Windows</summary>

You need PowerShell 5.1 or newer and `minisign` 0.11 or newer. Save [`axon-release.minisign.pub`](https://raw.githubusercontent.com/dinglebear-ai/axon/main/security/axon-release.minisign.pub) in the folder you are in. Then get the installer of a fixed version, check it, look at it, and run it:

```powershell
Invoke-WebRequest 'https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.ps1' -OutFile install.ps1
Invoke-WebRequest 'https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.ps1.sha256' -OutFile install.ps1.sha256
Invoke-WebRequest 'https://github.com/dinglebear-ai/axon/releases/download/vX.Y.Z/install.ps1.minisig' -OutFile install.ps1.minisig
if ((Get-FileHash .\install.ps1 -Algorithm SHA256).Hash.ToLowerInvariant() -ne ((Get-Content .\install.ps1.sha256).Split()[0]).ToLowerInvariant()) { throw 'installer checksum mismatch' }
$TrustedPublicKeyFile = Get-Content .\axon-release.minisign.pub -Raw
$TrustedPublicKey = ($TrustedPublicKeyFile -split "`r?`n" | Where-Object { $_ -and -not $_.StartsWith('untrusted comment:') } | Select-Object -First 1).Trim()
minisign -V -P $TrustedPublicKey -m install.ps1 -x install.ps1.minisig
Get-Content .\install.ps1
$env:AXON_UPDATE_MINISIGN_PUBKEY = $TrustedPublicKeyFile
.\install.ps1
```

It puts `axon.exe` in `%USERPROFILE%\.local\bin` and adds that folder to your PATH. `AXON_INSTALL_DRY_RUN`, `AXON_INSTALL_PREFIX`, `AXON_VERSION` and `AXON_INSTALL_SKIP_SETUP` work as on Linux.

</details>

### Build it yourself

You need Rust (the version is in `rust-toolchain.toml`), Node.js 24 or newer, and Docker with Compose.

```bash
git clone https://github.com/dinglebear-ai/axon.git
cd axon
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo build --release --bin axon
install -D -m 0755 target/release/axon ~/.local/bin/axon
axon setup
```

The 2 `npm` lines build the web page that goes into the program. `axon setup` makes the settings, starts the helper programs and Axon itself in Docker, and checks that they answer. After that, Axon is running on port 8001. [Getting started](docs/guides/getting-started.md) explains each step.

## Quick start

```bash
axon doctor
axon https://example.com --scope site --wait true
axon query "example domain"
axon ask "What did we index?"
```

1. `axon doctor` checks that Axon reaches its helper programs.
2. The second line reads a site. `--wait true` waits until it is done.
3. `query` shows you the passages that fit.
4. `ask` writes an answer with its sources.

There is more in [the quickstart](docs/guides/quickstart.md).

<a id="sources-and-scopes"></a>

## What it can read

Give `axon` an address or a folder. `--scope` says how much to read:

```bash
axon https://example.com/docs                             # a whole site
axon https://example.com/page          --scope page      # one page
axon /home/you/project                                   # a folder on your disk
axon github.com/owner/repo             --scope repo      # a Git repository
axon pypi.org/project/django           --scope page      # a package
axon reddit.com/r/rust                 --scope subreddit # a subreddit
```

Axon knows web pages, local folders, GitHub, GitLab, Gitea and other Git servers, packages on crates.io, npm, PyPI and Docker Hub, Reddit, YouTube, feeds and AI sessions. For many well-known sites it picks out the useful parts and leaves the rest. To turn that off, set `AXON_ENABLE_VERTICALS=false`.

| Command | What it does |
|---|---|
| `axon <source>` | Reads a source. Run it again to read what changed. `--max-pages` limits a site, and `--skip-embed` reads it without making it searchable |
| `axon scrape <url>` | Reads exactly one page and shows its text |
| `axon map <url>` | Lists the addresses on a site without reading the pages |
| `axon sessions` | Reads your Claude, Codex and Gemini sessions |

There is a guide for each: [web pages](docs/guides/web-crawls.md), [local folders](docs/guides/local-sources.md), [GitHub](docs/guides/github-repos.md), [packages](docs/guides/package-registries.md), [Reddit](docs/guides/ingest/reddit.md), [YouTube](docs/guides/ingest/youtube.md), [AI sessions](docs/guides/sessions.md), [command-line tools](docs/guides/cli-tool-sources.md) and [MCP tools](docs/guides/mcp-tool-sources.md).

<a id="retrieval-and-analysis"></a>

## Ask and search

| Command | What it does |
|---|---|
| `axon ask <question>` | Finds the right passages and writes an answer with sources |
| `axon query <text>` | Shows the passages that fit best |
| `axon retrieve <url>` | Shows what Axon stored from one source |
| `axon search <query>` | Searches the web. `--auto-source` also reads the results |
| `axon research <query>` | Searches the web, reads several pages and sums them up. `--auto-source` also keeps them |
| `axon summarize <url>...` | Sums up one or more pages |
| `axon extract <url>...` | Pulls certain facts out of pages, with an AI |
| `axon chat <message>` | Asks the AI directly, without looking anything up |
| `axon diff <a> <b>` | Shows what changed between 2 pages |
| `axon brand <url>` | Finds the colors, fonts and logos of a site |
| `axon endpoints <url>` | Finds the API addresses a site uses |
| `axon screenshot <url>` | Takes a picture of a whole page |
| `axon evaluate <question>` | Compares an answer with and without your sources, and lets an AI judge |
| `axon suggest [focus]` | Suggests what to read next |
| `axon train` | Asks you which of several results is better, to learn from it |

[Ask, query, retrieve and search](docs/guides/ask-query-retrieve-search.md) says when to use which.

`query` and `ask` look both for meaning and for exact words, and combine the two. A collection from a very old version has only the first. `axon migrate --from <old> --to <new>` copies it into the new form. Then set `server.default-collection` to the new one.

<a id="mcp"></a>

## Use it in your AI app

Axon has to be running. After `axon setup` it already is, in Docker. If you don't use Docker for Axon itself, start it with `axon serve`. Both use port 8001, so stop the one in Docker first with `docker stop axon`.

Add Axon to your app's MCP settings. The token is `AXON_HTTP_TOKEN` in `~/.axon/.env`:

```json
{
  "mcpServers": {
    "axon": {
      "url": "http://127.0.0.1:8001/mcp",
      "headers": { "Authorization": "Bearer your-axon-token" }
    }
  }
}
```

An app on the same machine can also start Axon itself, with the command `axon` and the argument `mcp`. See [connecting apps](docs/reference/mcp/connect.md).

For Claude Code there are 2 plugins. From a copy of this repository:

```bash
claude plugin install <path-to-this-repo>/plugins/install-axon
claude plugin install <path-to-this-repo>/plugins/axon
```

The first connects Claude to your Axon server, the second adds skills for using it. Neither installs Axon, and neither runs anything on its own. To check from a script whether Axon is up, run `axon setup plugin-hook`.

Your app sees one tool named `axon`, and its `action` says what to do:

```json
{ "action": "doctor" }
{ "action": "source", "source": "https://example.com", "scope": "site" }
{ "action": "ask", "query": "How does setup work?" }
{ "action": "query", "query": "embedding pipeline" }
{ "action": "jobs", "subaction": "events", "job_id": "<uuid>" }
{ "action": "watch", "subaction": "list" }
{ "action": "prune", "subaction": "plan" }
```

If you would rather have a tool for each thing, such as `query` and `jobs_get`, set `AXON_MCP_TOOL_PROJECTION` to `atomic`. `both` gives you both, and `legacy` is the default. `--mcp-tool-projection` does the same for one start of `axon mcp` or `axon serve mcp`, and wins over the setting. There is also a tool `axon_status_dashboard` that shows a small status page in apps that can show one.

`response_mode` decides how large answers come back: `path` gives you an `artifact_id` to fetch them with, `inline` the answer itself, `both` gives you both, and `auto_inline` lets Axon decide. Your app never sees a file path of the server. All fields are in the [tool reference](docs/reference/mcp/tool-schema.md), and there is an [overview](docs/reference/mcp/overview.md).

<a id="jobs-watches-and-cleanup"></a>

## Jobs, schedules and deleting

Reading a source is a job. With `--wait true` you wait for it. Without it, you get a job ID right away and the work goes on in the background. If no Axon is running to do it, the command starts a worker that stops by itself after 5 minutes without work. To turn that off, set `auto-worker = false` under `[jobs]` in `config.toml`. Then a job waits until `axon serve` or `axon jobs worker` runs.

```bash
axon jobs list                   # all jobs
axon jobs get <job_id>           # how far it is, and errors
axon jobs events <job_id>        # what happened, step by step
axon jobs stream                 # follow along live
axon jobs cancel <job_id>
axon jobs retry <job_id>
axon jobs recover                # pick up jobs that got stuck (admin)
axon jobs cleanup                # remove old finished jobs
axon jobs worker                 # work on jobs without a server
```

A watch reads a source again on a schedule, as long as Axon is running:

```bash
axon watch create <source> --every-seconds 86400   # once a day
axon watch list
axon watch exec <id>             # do it now
axon watch pause <id>
axon watch resume <id>
axon watch history <id>
axon watch delete <id>
```

`get`, `status` and `update` are there too.

Deleting always starts with a plan. You see what would go, and nothing is deleted until you confirm it with `--confirm` or `--yes`. **What you delete can't be brought back.**

```bash
axon prune plan <target>              # what would be deleted
axon prune exec <plan_id> --confirm   # delete it
axon reset                            # what a full reset would delete
axon reset --plan-id <plan_id> --yes  # delete everything Axon stored
```

## Memory

```bash
axon memory remember "..."        # save something
axon memory list
axon memory search "..."
axon memory show <id>
axon memory link <a> <b>          # these 2 belong together
axon memory supersede <old> <new> # this one replaces that one
axon memory context "..."         # what matters for this question
```

Memories are kept apart from everything else, in a collection named `axon_memory` (or `AXON_MEMORY_COLLECTION`). Ones you don't use slowly count for less, unless you pin them.

<a id="configuration-home-and-setup"></a>

## Settings

Everything is in `~/.axon`:

```text
~/.axon/
├── .env              addresses, tokens and passwords
├── config.toml       everything else you can tune
├── jobs.db           jobs, sources, connections and memory
├── output/           prepared texts
├── logs/axon.log     what Axon did
├── artifacts/        large results
├── screenshots/      pictures of pages
└── chrome-diagnostics/
```

If you set a thing in several places, the first wins: **a flag on the command line, an environment variable, `config.toml`, the default.**

- **`.env`** holds the addresses of the helper programs (`QDRANT_URL`, `TEI_URL`, `AXON_CHROME_REMOTE_URL`, `AXON_SEARXNG_URL`), the token for signing in (`AXON_HTTP_TOKEN`), and keys for other services. Keep it private.
- **`config.toml`** holds everything about how Axon searches, how many jobs run at once, how text is split, and logging.

`AXON_DATA_DIR` picks another folder. If you used `~/.local/share/axon` before, Axon doesn't move it for you. Move it to `~/.axon`, or set `AXON_DATA_DIR=~/.local/share/axon`.

```bash
axon setup init        # make ~/.axon, config.toml and .env
axon preflight         # check what Axon needs on this machine
axon doctor            # check that the helper programs answer
axon smoke             # read a test page and ask about it
```

`axon setup init` is safe to run again. It fills in what is missing and keeps your secrets. Put tokens and keys in `.env` or in environment variables, not on the command line, where other programs can see them.

[Configuration](docs/guides/configuration.md) has every setting, and [`config.example.toml`](config.example.toml) and [`.env.example`](.env.example) are templates.

<a id="llm-search-and-adapter-configuration"></a>

### Which AI writes the answers

| `AXON_LLM_BACKEND` | What else to set |
|---|---|
| `gemini-headless` (default) | Sign in once with Gemini CLI, or set `GEMINI_API_KEY` |
| `openai-compat` | `AXON_OPENAI_BASE_URL` (the main address, without `/chat/completions`) and `AXON_SYNTHESIS_OPENAI_MODEL` |
| `codex-app-server` | Codex signed in on this machine, and `AXON_SYNTHESIS_CODEX_MODEL` if you want a certain model |

The `AXON_SYNTHESIS_*_MODEL` settings are for answers, and `AXON_CHAT_*_MODEL` for `axon chat`. How many run at once and how long they may take is in `[providers.llm]` in `config.toml`.

### Keys for other services

- **Web search**: your own SearXNG (`AXON_SEARXNG_URL`), or Tavily (`TAVILY_API_KEY`) if you have none. `providers.search.research-full-content` decides whether research reads whole pages or only the short texts from the search.
- **Private or many repositories**: `GITHUB_TOKEN`, `GITLAB_TOKEN`, `GITEA_TOKEN`.
- **Reddit**: `REDDIT_CLIENT_ID` and `REDDIT_CLIENT_SECRET`.
- **Hugging Face**: `HF_TOKEN`.
- **Sending what Axon finds to Depot**: `AXON_ARTIFACT_CANDIDATE_DEPOT_URL` and `AXON_ARTIFACT_CANDIDATE_DEPOT_TOKEN`. Set both or neither: with only one, or a wrong one, Axon doesn't start.

<a id="deployment-contract"></a>
<a id="deploy"></a>

## Run it as a server

`axon serve` is one program with the web page, the REST API, MCP and the background work. It listens on `127.0.0.1:8001`, so only on this machine.

For a server that always runs, use systemd:

- **On the machine itself.** Install the program, add [`deploy/systemd/axon.service`](deploy/systemd/axon.service) and turn it on. [The systemd guide](deploy/systemd/README.md) has the steps.
- **In an Incus container.** [`deploy/incus/bootstrap.sh`](deploy/incus/README.md) sets up one Ubuntu 26.04 container with Chrome and, if you like, Qdrant, and puts an Axon you built into it. TEI runs on the machine around it. Axon's own service in the container is off until you set `AXON_INCUS_RUN_SERVER=true`. Read the guide first: it says which database Axon may use there.

`axon setup` and `axon compose up` also start Axon in Docker. That is fine for trying it out. For everyday use, run the program itself as above and use Docker only for Qdrant, TEI and Chrome. `docker-compose.prod.yaml` has their versions and ports.

Axon doesn't use Postgres, Redis, RabbitMQ, Neo4j or separate worker services.

<a id="http-api-and-surfaces"></a>

## Web page and REST API

While Axon runs, in Docker or with `axon serve`, you find at `http://127.0.0.1:8001`:

- `/`: a web page to set up Axon, see how it is doing and run commands
- `/v1/...`: the REST API, such as `/v1/sources`, `/v1/jobs`, `/v1/query` and `/v1/ask`. Work that takes long returns `202` with a job ID and an address to ask how it is going
- `/mcp`: for AI apps
- `/docs`: the REST API explained, to try in your browser. The same as a file is at `/openapi.json`

`AXON_HTTP_HOST` and `AXON_HTTP_PORT` change the address. Before other machines can reach Axon, it needs a sign-in: a token (`AXON_HTTP_TOKEN`) or Google sign-in (`AXON_AUTH_MODE=oauth`). Without either, it only accepts its own machine. The same sign-in counts for `/mcp` and `/v1`. Read [security](docs/operations/security.md) before you open it up.

There are also apps, each with its own README: a desktop app called [Palette](apps/palette-tauri/README.md), an [Android app](apps/android/README.md) and a [Chrome extension](apps/chrome-extension/README.md).

<a id="cli"></a>

## All commands

`axon <command> --help` explains a command. There are 113, in the [list of commands](docs/reference/cli/commands.md), which is made from the program itself ([as JSON](docs/reference/cli/commands.json)). To try something small first, `axon status` and `axon stats` show how Axon is doing, and `axon sources` shows what it has read.

## Troubleshooting

```bash
axon preflight
axon doctor

# if Axon runs under systemd
systemctl status axon
journalctl -u axon -f

# if it runs in Incus
incus exec axon -- axon doctor
incus exec axon -- systemctl status axon-native
incus exec axon -- journalctl -u axon-native -f
```

- **A job never gets going.** Look with `axon jobs get <job_id>` and in `~/.axon/logs/axon.log`. If you set `auto-worker = false`, nothing works on jobs until you start `axon serve` or `axon jobs worker`, or use `--wait true`.
- **`axon serve` stops with `worker_already_active`.** A background worker is still there from an earlier command. Wait until it stops, 5 minutes after its last job, and start Axon again. The same happens when Axon already runs in Docker.
- **The first start takes long.** TEI downloads its model first.
- **The graphics card isn't found.** Check `nvidia-smi`, and the NVIDIA Container Toolkit on the machine that runs TEI.
- **The AI isn't signed in.** For Gemini, sign in once with Gemini CLI itself. For a service like OpenAI's, set `AXON_LLM_BACKEND=openai-compat`, `AXON_OPENAI_BASE_URL` and `AXON_SYNTHESIS_OPENAI_MODEL`.
- **An app can't sign in.** Its token has to be the same as `AXON_HTTP_TOKEN` in `~/.axon/.env`.
- **The command line doesn't see what the server read.** In Incus, Axon's data is in `/mnt/axon-data` in the container, which is `~/.axon-incus` outside. The `axon` on your machine uses `~/.axon`. They stay apart on purpose.

<a id="the-unified-source-pipeline"></a>

## How Axon works

Everything you give Axon goes the same way, no matter what it is or how you ask for it:

```text
your request
  → find out what it is            (axon-route)
  → fetch it                       (axon-adapters)
  → note what is new or changed    (axon-ledger)
  → read and split the text        (axon-document, axon-parse, axon-extract)
  → turn it into numbers           (axon-embedding)
  → store it, so it can be found   (axon-vectors, axon-retrieval)
  → link it, and clean up          (axon-graph, axon-prune)
```

One job ID follows the work through all of it, so logs, results and status belong together. The design behind it is in [`docs/pipeline-unification/`](docs/pipeline-unification/README.md). It is built, and kept as a record. [The architecture overview](docs/architecture/overview.md) describes the code as it is.

<a id="development"></a>

## Work on Axon

Start with [AGENTS.md](AGENTS.md), which has the rules for this code (`CLAUDE.md` and `GEMINI.md` are links to it), and [contributing](docs/development/contributing.md). If you change documentation, read [this](docs/development/documentation.md) too.

```bash
cargo build --bin axon                 # quick build for testing
cargo build --release --bin axon       # fast program
cargo check                            # only check the types

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --features test-helpers -- -D warnings
cargo test --workspace --features test-helpers
```

`just --list` shows the common tasks. `just verify` runs the large check, `just fix` repairs format and lint, and `just precommit` checks what you are about to commit. `./scripts/install-git-hooks.sh` sets up the checks before each commit.

To get the helper programs for testing:

- `just services-up` starts Qdrant, TEI and Chrome.
- `just services-up-external-qdrant` starts only TEI and Chrome, and uses the Qdrant in `AXON_EXTERNAL_QDRANT_URL`.
- `just services-down` removes them.

Their ports are open only on your own machine. Don't open them on your network, because they have no sign-in.

Rules for Rust files: no `mod.rs`, tests in a `foo_tests.rs` next to `foo.rs`, at most 500 lines in a file and 120 in a function (a warning from 80). Tests, benchmarks and configuration are exempt.

<a id="release-gates"></a>

### Releases

Before a release, CI has to pass: format, lint, tests, the generated references, the Docker image, a start of the whole Compose setup, and a speed test of TEI on an RTX 4070.

Each part has its own version. release-please takes care of the desktop, Android and Chrome apps, so leave their version files alone. The `axon` program is different: a pull request that changes its code raises the version itself, and merging it puts out a release.

```bash
cargo xtask bump-version patch --component cli    # or minor, or major
cargo xtask check-release-versions --base origin/main --head HEAD --mode pr
```

`AGENTS.md` has the details.

<a id="documentation"></a>

## More documentation

| For | Read |
|---|---|
| First steps | [Quickstart](docs/guides/quickstart.md), [getting started](docs/guides/getting-started.md), [configuration](docs/guides/configuration.md) |
| Running it | [Deployment](docs/operations/deployment.md), [everyday work](docs/operations/operations.md), [security](docs/operations/security.md), [speed](docs/operations/performance.md) |
| Changing it | [Contributing](docs/development/contributing.md), adding a [source](docs/development/adding-source-adapter.md), an [MCP action](docs/development/adding-mcp-action.md) or a [REST route](docs/development/adding-rest-route.md) |
| Exact references, made from the code | [REST API](docs/reference/rest/openapi.json), [its data types](docs/reference/api/schemas.json), [MCP tool](docs/reference/mcp/tool-schema.json), [settings](docs/reference/config/config.schema.json), [database](docs/reference/runtime/database-schema.json), [graph](docs/reference/sources/graph.schema.json), [stored passages](docs/reference/sources/vector-payload.schema.json), [events](docs/reference/runtime/events.schema.json), [helper programs](docs/reference/runtime/provider-capabilities.schema.json) |
| Everything | [The list of all documents](docs/README.md), and [what changed in each version](CHANGELOG.md) |

Each crate has a guide for AI agents in `crates/<name>/src/CLAUDE.md`.

## Related servers

- [labby](https://github.com/dinglebear-ai/labby): one place to connect all your MCP servers
- [cortex](https://github.com/dinglebear-ai/cortex): find out what went wrong on your machines
- [unraid](https://github.com/dinglebear-ai/unraid): Unraid
- [runifi](https://github.com/dinglebear-ai/runifi): UniFi networks
- [rtailscale](https://github.com/dinglebear-ai/rtailscale): Tailscale
- [rarcane](https://github.com/dinglebear-ai/rarcane): Docker through Arcane
- [rapprise](https://github.com/dinglebear-ai/rapprise) and [rgotify](https://github.com/dinglebear-ai/rgotify): notifications
- [yarr](https://github.com/dinglebear-ai/yarr): Sonarr, Radarr, Prowlarr and Plex
- [synapse](https://github.com/dinglebear-ai/synapse): your servers and containers
- [soma](https://github.com/jmagar/soma): a base for building MCP servers
- [ytdl-rmcp](https://github.com/jmagar/ytdl-rmcp): downloading media
- [lumen](https://github.com/jmagar/lumen): searching code on your machine by meaning

## License

Original Dinglebear-authored portions of this project are licensed under [AGPL-3.0-only](LICENSE). Separate commercial licensing is available for organizations that need terms outside the AGPL. Third-party material remains under its original license. See [LICENSING.md](LICENSING.md).
