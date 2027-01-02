---
title: "Command-line tools"
created: 2026-07-15
updated: 2027-01-02
---

# Command-line tools

An app can have Axon keep the help text of a command-line tool, so that you can search it. This means running programs for somebody else, so **it is off, and it doesn't work from the `axon` command line.** There, `axon "cli:rg --help"` is refused.

## Turn it on

You need all of this:

1. `AXON_ALLOW_TOOL_EXECUTION=true`
2. The exact command in `AXON_TOOL_COMMAND_ALLOWLIST`, with commas between several
3. An app that signs in with Google and has the permission `axon:execute`. The token in `AXON_HTTP_TOKEN` never has it

The app then asks for the source `cli:rg --help` with the scope `api` and the option `execution_mode=execute`. Without that option, Axon only records that the tool exists and stores nothing to search.

## What Axon does to stay safe

- It runs the command directly, never through a shell.
- The command only sees the environment variables in `AXON_TOOL_ENV_ALLOWLIST`.
- It may run for `AXON_TOOL_TIMEOUT_MS` and write `AXON_MAX_TOOL_OUTPUT_BYTES`.
- It can't name paths that look like they hold passwords or keys, and passwords are removed from what is stored.
- If anything is missing, nothing runs.
