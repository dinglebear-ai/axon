---
title: "Getting started"
created: 2026-04-04
updated: 2027-01-02
---

# Getting started

This guide builds Axon from its source and gets it running on your own machine.

## What you need

| Program | Version | What for |
|---|---|---|
| Rust | 1.97.1, as in `rust-toolchain.toml` | Building Axon |
| Node.js with npm | 24 or newer | Building the web page |
| Docker with Compose | Docker 24, Compose v2, or newer | Running Qdrant, TEI and Chrome |

TEI, the program that makes text comparable by meaning, needs an NVIDIA graphics card. If you have none, see [when TEI stops right away](#tei-stops-right-away).

If you want to work on Axon, `just` (runs common tasks), `mold` (faster builds), `kache` (keeps earlier builds) and `cargo-nextest` (faster tests) help too. How to install them all is in [what you need to build Axon](../architecture/stack/pre-reqs.md).

## 1. Get the source

```bash
git clone https://github.com/dinglebear-ai/axon.git
cd axon
```

## 2. Build and install

```bash
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo build --release --bin axon
install -D -m 0755 target/release/axon ~/.local/bin/axon
```

The 2 `npm` lines build the web page, which becomes part of the program. If `axon` isn't found afterwards, add `~/.local/bin` to your `PATH`.

If you change Axon often, use `./scripts/axon` in place of `axon`. It builds first when something changed.

## 3. Make the settings

```bash
axon setup init
```

This makes `~/.axon` with `config.toml`, `.env` and the files for Docker. You can run it again at any time. It fills in what is missing and keeps what you have.

For use on your own machine there is nothing to fill in. Axon listens only there, and makes its own token, `AXON_HTTP_TOKEN`.

Some things need an account or a key of their own, in `~/.axon/.env`:

| For | You need |
|---|---|
| Answers and summaries (`ask`, `research`, `evaluate`, `suggest`) | Gemini CLI, signed in. Or [another AI](configuration.md#llm-runtime) |
| Searching the web | `AXON_SEARXNG_URL` or `TAVILY_API_KEY` |
| Many or private GitHub repositories | `GITHUB_TOKEN` |
| Reddit | `REDDIT_CLIENT_ID` and `REDDIT_CLIENT_SECRET` |
| Signing in with Google | `AXON_PUBLIC_URL`, `AXON_GOOGLE_CLIENT_ID`, `AXON_GOOGLE_CLIENT_SECRET` and `AXON_AUTH_ADMIN_EMAIL` |

To see what is set and where:

```bash
axon config path
axon config list
```

## 4. Start everything

```bash
axon compose up
```

This downloads and starts Qdrant, TEI, Chrome and Axon itself in Docker, and then shows their messages. Press Ctrl+C when you have seen enough. They keep running. `axon compose down` stops them.

The first start takes a while, because TEI downloads its model.

`axon setup` does steps 3 and 4 in one go and checks the result.

Docker is good for trying Axon out. On a server, run Axon itself [with systemd](../../deploy/systemd/README.md) and leave only the helper programs in Docker.

## 5. Check and try it

```bash
axon preflight
axon doctor
axon scrape https://example.com --wait true
axon smoke
```

`preflight` checks what this machine needs, `doctor` whether the helper programs answer, and `smoke` reads a test page and asks a question about it. The web page is at `http://localhost:8001`.

Next, try the [quickstart](quickstart.md), or [connect your AI apps](../reference/mcp/connect.md).

## When something doesn't work

### A program can't be reached

- See whether everything runs: `docker ps`.
- Check the addresses in `~/.axon/.env`.

### The build can't download something

Axon's parts come from crates.io. Check your connection and try `cargo fetch`.

### TEI stops right away

- It needs an NVIDIA graphics card with its driver. `nvidia-smi` shows whether the card is found.
- Without one, set `TEI_URL` to a TEI on another machine, or to one that runs on the processor.
- It may still be downloading its model, or have failed to. See its messages: `docker compose --env-file ~/.axon/.env -f docker-compose.prod.yaml logs axon-tei`

### The web page doesn't open

- Is Axon running? Look for `axon` in `docker ps`. If you don't run it in Docker, start `axon serve`.
- Is another program using port 8001? `lsof -i :8001` tells you.
