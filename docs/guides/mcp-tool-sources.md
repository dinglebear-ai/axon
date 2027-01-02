---
title: "MCP tools"
created: 2026-07-15
updated: 2027-01-02
---

# MCP tools

An app can have Axon keep what an MCP tool is for, or what it answers, so that you can search it.

The name of such a source is `mcp:<server>/<tool>`, for example `mcp:labby/search`. Like [command-line tools](cli-tool-sources.md), this is refused on the `axon` command line and needs an app with the permission `axon:execute`.

**By default, Axon doesn't call the tool.** It only records that the tool exists, and stores nothing to search.

## Let Axon call a tool

You need all of this:

1. `AXON_ALLOW_TOOL_EXECUTION=true`
2. The exact tool in `AXON_MCP_TOOL_ALLOWLIST`
3. A program on the server that makes the call, in `AXON_MCP_CALLER_COMMAND`, and the same program in `AXON_MCP_CALLER_ALLOWLIST`
4. A request with the scope `api` and the option `execution_mode=call`

## The plan: let Labby make the call

The rest of this page is for people who work on Axon. It describes a design that isn't built yet.

Axon should not sign in to every MCP server itself. Labby should do that:

```text
Axon's mcp_tool adapter
  → Axon's own account in Labby
  → a Labby tool or snippet
  → the MCP server, signed in through Labby
  → an axon.mcp-ingest/v1 snapshot
  → Axon's normal steps: compare, prepare, store
```

- **Labby** finds the servers, signs in, decides who may use which tool, and makes the call.
- **Axon** decides what a source is, compares it with the last time, and prepares, stores, searches and cleans up.

Labby keeps sign-ins apart for each person. On a server with one user, Axon may have an account of its own in Labby that is allowed to use the servers you want. With several users, Axon must pass on who is asking, or have been given that right. It must not quietly use one person's sign-in for everybody.

`axon-services` should hand the Labby connection to `McpToolSourceAdapter`. `axon-adapters` stays free of anything about Labby.

### One call, one snapshot

For sources such as Asana or Linear, the Labby tool may return everything at once, up to a limit. `McpToolSourceAdapter::materialize` should call Labby once and write the `axon.mcp-ingest/v1` answer to a temporary folder:

- The system makes the folder, with a name nobody can guess, open only to its owner (`0700`).
- The file must be new, and open only to its owner (`0600`).
- It must never follow a link that the caller chose, and never log the path or the contents.
- File and folder must be removed on success, error, cancel and crash.

`discover`, `acquire` and `normalize` then all work on that one file. Registries, Reddit and feeds already work like this.

If the snapshot is complete, what is missing from it may be treated as deleted. If it is only a part, nothing may be treated as deleted unless the answer says so.

### Safety

Axon keeps its own checks although Labby makes the call: `axon:execute`, the exact list of tools, a record of who was allowed what, limits on time and size, and removing passwords. Labby checks its own rules on top.

Once this is built, the settings `mcp_caller_command` and `mcp_caller_allowlist` should go. [Adding a source adapter](../development/adding-source-adapter.md#labby-backed-mcp-migration-code-impact) lists the code to change.
