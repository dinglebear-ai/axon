# Run Axon with systemd

This keeps Axon running on a Linux machine, also after a restart. One program, `axon serve`, has the web page, the REST API, MCP and the background work.

## What you need

- Linux with systemd.
- An `axon` program. [Download it](../../README.md#download-it) or [build it](../../docs/guides/getting-started.md).
- Qdrant, TEI and Chrome, in Docker on this machine or on another one. Axon only needs their addresses. See [the helper programs](#the-helper-programs).

## Install

Run this as root, in a copy of this repository:

```bash
# a user and a folder only for Axon
useradd --system --home /var/lib/axon --shell /usr/sbin/nologin axon
install -d -o axon -g axon /var/lib/axon

# the program
install -m 0755 target/release/axon /usr/local/bin/axon

# the settings
install -d /etc/axon
install -m 0640 -o root -g axon .env.example /etc/axon/axon.env
nano /etc/axon/axon.env
```

In `axon.env`, set both `AXON_DATA_DIR` and `AXON_HOME` to `/var/lib/axon`. If you leave them empty, Axon keeps its data in `/var/lib/axon/.axon` instead. Also fill in `QDRANT_URL`, `TEI_URL`, `AXON_CHROME_REMOTE_URL` and `AXON_HTTP_TOKEN`. For the token, use something long that nobody can guess, such as the output of `openssl rand -hex 32`. Then start it:

```bash
install -m 0644 deploy/systemd/axon.service /etc/systemd/system/axon.service
systemctl daemon-reload
systemctl enable --now axon
```

Axon keeps its data in `/var/lib/axon`.

## Reach it from other machines

Axon listens on `127.0.0.1:8001`, so only this machine can reach it. Put a web server such as nginx, Caddy or SWAG in front of it, or use Tailscale. If your network is safe enough, you can also set `AXON_HTTP_HOST=0.0.0.0` in `/etc/axon/axon.env`. Read [security](../../docs/operations/security.md) first.

## Everyday work

```bash
systemctl status axon
systemctl restart axon
journalctl -u axon -f              # follow the log
journalctl -u axon --since today
```

To run an `axon` command with the same data and settings:

```bash
sudo -u axon env AXON_DATA_DIR=/var/lib/axon AXON_ENV_FILE=/etc/axon/axon.env axon doctor
```

`preflight` and `status` work the same way.

## Update

Build the new version, then:

```bash
install -m 0755 target/release/axon /usr/local/bin/axon
systemctl restart axon
```

If you use the downloads, this gets the newest version, checks its signature and replaces the program, without a build:

```bash
AXON_UPDATE_INSTALL_PATH=/usr/local/bin/axon axon update --no-container
systemctl restart axon
```

## The helper programs

`docker-compose.prod.yaml` starts them with the right versions. They are open only on the machine itself:

| Program | Image | Port |
|---|---|---|
| Qdrant | `qdrant/qdrant:v1.18.2` | `53333`, and `53334` for gRPC |
| TEI | `ghcr.io/huggingface/text-embeddings-inference:89-1.9` | `52000`. Needs an NVIDIA graphics card |
| Chrome | built from `config/chrome/Dockerfile` | `6000`, `9222` and `9223` |

`just services-up` starts only these 3.

## systemd or Incus?

Both run the same program. Use systemd if you already have Qdrant and TEI somewhere, or don't know Incus. [Incus](../incus/README.md) puts Axon and its helpers into a container of their own.
