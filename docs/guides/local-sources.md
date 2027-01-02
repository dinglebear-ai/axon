---
title: "Local folders and files"
created: 2026-07-15
updated: 2027-01-02
---

# Local folders and files

```bash
axon ./my-project --wait true
axon ~/notes/plan.md --scope file --wait true
```

Run the same command again to read only what changed. Files you deleted also leave the search.

## What Axon leaves out

- What your `.gitignore` leaves out
- Files that look like they hold passwords or keys, such as `.env`, `id_rsa` and `.pem` files
- Files over 16 MiB, and files that aren't text
- Files made by other programs, such as lock files
- Links to other places. Axon doesn't follow them
- Very short files, of less than about 200 characters

## When someone else asks

On the command line you can read anything that you can open yourself. Apps that use Axon over the network can't read any folder of the server until you allow it with `AXON_SOURCE_LOCAL_ALLOWED_ROOTS`. See [configuration](configuration.md#mcp-server).
