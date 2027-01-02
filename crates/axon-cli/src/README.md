# src/cli
Last Modified: 2026-03-03

CLI command routing and command handlers for the `axon` binary.

## Purpose
- Translate parsed command/config state into concrete command execution.
- Keep command-specific orchestration out of `lib.rs` dispatch.
- Provide shared command helpers for URL parsing, job control, and status output.

## Responsibilities
- Command entrypoint modules under `commands/` (full command surface is documented in the repository [README command list](../../../README.md#all-commands)).
- Subcommand lifecycle actions for async jobs (`status`, `cancel`, `errors`, `list`, `cleanup`, `clear`, `recover`, `worker`) where applicable.
- Shared parsing and command wiring helpers in `commands/common.rs` and `commands/job_contracts.rs`.

## Key Files
- `commands.rs`: top-level command module surface.
- `commands/common_urls.rs`: URL parsing/glob expansion helpers (`truncate_chars`, `parse_urls`, `start_url_from_cfg`).
- `commands/common_jobs.rs`: job lifecycle renderers (`handle_job_status/cancel/errors/list/cleanup/clear/recover`).
- `commands/job_contracts.rs` + `commands/job_contracts/*`: stable JSON output types for `--json` callers.
- `commands/source.rs`, `commands/sessions.rs`, and source-specific helpers:
  unified source command flow and local convenience commands.
- `commands/status.rs` + `commands/status/*`: queue and runtime status reporting.
- `commands/doctor.rs` + `commands/doctor/render.rs`: connectivity checks and doctor output rendering.

## Integration Points
- Receives `Config` resolved by `src/core/config/*`.
- Calls the unified source pipeline through service request DTOs.
- Dispatches async workloads into `src/jobs` workers/queues.
- Uses vector operations in `src/vector/ops` for query/retrieve/ask/evaluate flows.
- Bridges web execution path via `commands/serve.rs`.

## Notes
- This module is orchestration-heavy; avoid embedding low-level business logic here.
- Shared command behavior should be centralized in `common.rs`,
  `common_jobs.rs`, and source/action helpers to prevent drift across
  subcommands.

## Related Docs
- [Repository README](../../../README.md)
- [Architecture](../../../docs/architecture/overview.md)
- [Docs Index](../../../docs/README.md)
