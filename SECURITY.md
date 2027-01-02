# Security

## Report a problem

Please don't open a public issue. Use [Report a vulnerability](https://github.com/dinglebear-ai/axon/security/advisories/new) instead, so only the people who work on Axon see it.

## The key that signs Axon's downloads

Every release from `v7.5.11` on is signed. This is the public key, also in [`security/axon-release.minisign.pub`](security/axon-release.minisign.pub):

```text
RWT3NloIAzUfxeEjM1VmR1WDX7mgDRwcLW+YG2PeSbuir58UW+afCsbJ
```

Its ID is `C51F3503085A36F7`. [`minisign`](https://jedisct1.github.io/minisign/) 0.11 and newer can read it.

`install.sh`, `install.ps1` and `axon update` refuse a download that isn't signed with this key. Take the key from this repository, never from a file next to a download. Releases before `v7.5.11` have no signatures.

How Axon protects your data while it runs is in the [security guide](docs/operations/security.md).
