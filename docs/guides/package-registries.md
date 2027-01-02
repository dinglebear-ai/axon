---
title: "Packages"
created: 2026-07-15
updated: 2027-01-02
---

# Packages

Give Axon the page of the package:

```bash
axon https://www.npmjs.com/package/react --scope page --wait true
axon https://pypi.org/project/django --scope page --wait true
axon https://crates.io/crates/serde --scope page --wait true
axon https://hub.docker.com/_/postgres --scope page --wait true
```

Axon knows these sites and keeps what matters: the description or README, the version, and where the code is. Without `--scope page`, it also follows links on the page.

To read the code itself, give Axon the address of the repository.

## Short names

`npm:react` and `pypi:django` work too. They ask the registry itself and don't open the page. `crates:serde` gives you only the short description, so use the page for crates.io. There is no short name for Docker images.
