# Run Axon in an Incus container

[Incus](https://linuxcontainers.org/incus/) runs small Linux systems next to each other on one machine. `bootstrap.sh` sets one up for Axon:

- **Chrome**, and Qdrant if you like, run in Docker inside the container.
- **TEI** runs outside, on the machine itself, because it needs the graphics card.
- **Axon** is copied into the container, but its server there is **off** until you turn it on.

If you don't know Incus, [systemd](../systemd/README.md) is easier.

## Before you start

- **Ubuntu 26.04 on the machine itself.** The container has the same version, so that an Axon you build outside also runs inside. The script stops if they don't fit.
- An Axon program, built with `cargo build --profile release-fast --bin axon`. Another one goes in `AXON_INCUS_BINARY`.
- The address of TEI, and of Qdrant if you already have one.

**Change `profile.yaml` first.** It names 2 folders in the home of a certain user. Put your own there:

| On your machine | In the container | What it is for |
|---|---|---|
| `~/.axon-incus` | `/mnt/axon-data` | Axon's data and settings |
| `~/.axon-incus-gemini` | `/mnt/axon-gemini`, read-only | Where Gemini CLI is signed in |

## Set it up

With your own Qdrant:

```bash
AXON_EXTERNAL_QDRANT_URL=http://198.51.100.5:53333 \
AXON_EXTERNAL_TEI_URL=http://198.51.100.5:52000 \
  deploy/incus/bootstrap.sh external-qdrant
```

With Qdrant in the container:

```bash
AXON_EXTERNAL_TEI_URL=http://198.51.100.5:52000 \
  deploy/incus/bootstrap.sh bundled-qdrant
```

You can run it again at any time, for example to bring in a new Axon. It keeps a profile that is already there, so changes to `profile.yaml` don't reach it by themselves. To load them:

```bash
incus profile edit axon-container-profile < deploy/incus/profile.yaml
```

`install-boot-service.sh` runs the script each time the machine starts.

## Turn on Axon's server

```bash
AXON_INCUS_RUN_SERVER=true
```

Add this in front of `bootstrap.sh`, **but only if no Axon outside the container uses the same data.** 2 programs on both sides of the container can damage the jobs database. If you want the server outside, leave this off and use the container only for Chrome and Qdrant.

To reach the server from outside, also set an address:

```bash
AXON_INCUS_PUBLISH_LISTEN=198.51.100.4:40090
```

**Use one certain address, never `0.0.0.0`**, or everybody on your network can reach it. Set it each time you run the script. If you make the container anew without it, Axon can't be reached.

Chrome is always open on the machine itself, on `127.0.0.1:6000` and `127.0.0.1:9222`.

## All options

| Setting | Default | What it does |
|---|---|---|
| `AXON_EXTERNAL_QDRANT_URL` | none | Your Qdrant. Needed for `external-qdrant` |
| `AXON_EXTERNAL_TEI_URL` | none | Your TEI. Needed unless TEI is in the container |
| `AXON_INCUS_CONTAINER` | `axon` | Name of the container |
| `AXON_INCUS_BINARY` | `target/release-fast/axon` | The Axon to copy |
| `AXON_INCUS_RUN_SERVER` | `false` | Run Axon's server in the container |
| `AXON_INCUS_PUBLISH_LISTEN` | none | Address and port to reach it |
| `AXON_INCUS_TEI_MODE` | `external` | `bundled` runs TEI in the container |
| `AXON_INCUS_READINESS_TIMEOUT_SECS` | `360` | How long to wait for everything to start |

## Where your data is

In `~/.axon-incus`, **not** in `~/.axon`. An `axon` command that you run outside the container uses `~/.axon` and doesn't see it. This is on purpose: Linux doesn't let the container write files as your own user.

If something looks empty or old, first check which folder you are looking at.

The container has users of its own. User 1000 in it has another number outside, and a new container gets a new number. So after you make the container anew, give it the folders again:

```bash
incus config get axon volatile.idmap.current    # shows the number that belongs to 0
```

Add 1000 to that number, and `chown -R` both folders to the result. Check that Axon can write before you go on.

## When something doesn't work

```bash
incus exec axon -- axon doctor
incus exec axon -- systemctl status axon-native
incus exec axon -- journalctl -u axon-native -f
```

## Move from an older container

If your container isn't Ubuntu 26.04, the script stops. Keep the old one until the new one works:

```bash
container="${AXON_INCUS_CONTAINER:-axon}"
retired="${container}-legacy-$(date +%Y%m%d)"

# save it, and write down its devices
incus snapshot create "$container" pre-ubuntu-26-04
incus config show "$container" --expanded > "${container}-legacy-expanded.yaml"
incus config device show "$container" > "${container}-legacy-devices.yaml"
incus stop "$container"
incus rename "$container" "$retired"

# make the new one. Use the same address as before
AXON_INCUS_PUBLISH_LISTEN=198.51.100.4:40090 \
AXON_INCUS_RUN_SERVER=true \
AXON_EXTERNAL_QDRANT_URL=http://198.51.100.5:53333 \
AXON_EXTERNAL_TEI_URL=http://198.51.100.5:52000 \
  deploy/incus/bootstrap.sh external-qdrant
```

Then give it the folders, as above. Delete the old container only when the new one has run well for a while. Until then, it is your way back.

## TEI in the container

This is only for `AXON_INCUS_TEI_MODE=bundled`. Docker in the container then needs the graphics card, and the script sets that up each time it runs. If TEI doesn't find the card after a restart (`nvidia-container-cli: mount error`), run the script again, or renew the device yourself:

```bash
incus config device remove <container> nvidia-procfs
incus config device add <container> nvidia-procfs disk \
  source=/proc/driver/nvidia/gpus/0000:03:00.0 \
  path=/proc/driver/nvidia/gpus/0000:03:00.0
```

Put in the address of your own card, and in `AXON_GPU_PCI_ADDRESS` for the script.

## Why it is built this way

- **Axon doesn't run in Docker in the container.** When it did, connections from outside broke off on the way through Docker's port forwarding. Started directly, it works.
- **The container isn't privileged, and has users of its own** (`security.privileged: "false"`, `security.idmap.isolated: "true"`), so a break-in there doesn't make anyone root on your machine. `security.nesting` and the `syscalls.intercept` settings let Docker run in it.
- **24 GiB of memory** is enough for Qdrant and TEI in the container. Without them, it needs far less.
