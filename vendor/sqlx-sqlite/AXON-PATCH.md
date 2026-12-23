# Vendored SQLx SQLite 0.8.6

Source: crates.io sqlx-sqlite 0.8.6, MIT/Apache-2.0. Upstream Rust sources and licenses are unchanged except three doc-comment trailing whitespace normalizations. The normalized manifest is patched to accept libsqlite3-sys 0.39, addressing RUSTSEC-2026-0459 while Spider still requires SQLx 0.8. Cargo.toml.orig is the untouched published manifest. Remove this patch once Spider and Axon can both use SQLx 0.9.

Published archive SHA-256 (matches the pre-remediation workspace Cargo.lock):
`c2d12fe70b2c1b4401038055f90f151b78208de1f9f89a7dbfd41587a10c3eea`.

Upstream commit: `bab1b022bd56a64f9a08b46b36b97c5cff19d77e`. The existing SQLx 0.8 ABI is retained; the functional patch changes the normalized manifest from libsqlite3-sys 0.30.1 to the 0.39 line. Keep rusqlite and the explicit axon-core binding pin on that same line.

The normalized manifest is formatted by Axon’s TOML gate. The exact
`vendor/sqlx-sqlite/src/**` path is excluded from Axon’s first-party
monolith and staged Rust formatting checks (as the existing no-mod-rs
checker already excludes vendor code). First-party sources, all dependency
audit checks and workspace compile/lint gates still run.
