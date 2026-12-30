# Changelog

All notable changes to this project will be documented in this file.

## [0.1.2] — 2026-12-30

### Added
- **Cross-platform stdio integration tests:** Added `tests/stdio_integration.rs` with a self-invoked mock MCP server verifying multi-page `tools/list`, `contentHash` output, and pagination cycle detection with zero external runtime dependencies.
- **Windows spawn hint:** Added an actionable `.cmd` shim hint when spawning `npx`, `npm`, `pnpx`, `pnpm`, or `yarn` fails with `NotFound` on Windows.
- **v1 baseline warning in `diff`:** Prints a warning to `stderr` when diffing a `schemaVersion: 1` lockfile without `contentHash` (keeping `stdout` clean for JSON/Markdown output).
- **CI job summary docs:** Documented piping `--format markdown` straight into `$GITHUB_STEP_SUMMARY` in `docs/ci-integration.md`.

### Fixed
- **Deterministic top-tools ordering:** Added `(server, tool)` tie-breaking when multiple tools share the same token count in both table and Markdown reports.

## [0.1.1] — 2026-12-30

### Fixed
- **UTF-8 safe stderr truncation:** Replaced raw byte-slice truncation in `src/transport/stdio.rs` with `truncate_utf8_tail`, bounded stderr capture to a 64 KiB rolling tail (`append_tail`), and added `HashSet` cursor cycle detection plus a `MAX_TOOL_PAGES = 100` guard on `tools/list` pagination.
- **TOTAL row error status:** Fixed `TOTAL` row displaying `OK` instead of `ERROR` when `inspect` or `check` encounters a server error.
- **Secret redaction ordering:** Sorted secret environment variable values longest-first (after trimming, length `>= 4`) so shorter substrings cannot leave partial secret fragments.
- **CI workflow:** Triggered CI on both `main` and `master` branches and dropped `--locked` while `Cargo.lock` is untracked.
- **Docs URLs:** Fixed install script URLs in `README.md` and `docs/*.md` from `/main/` to `/master/`.

### Added
- **Concurrent server scanning:** Bounded parallel scanning with `tokio::sync::Semaphore` + `JoinSet` and `--concurrency` (default `4`) on `check`, `snapshot`, and `diff`.
- **Snapshot & diff flags:** Added `--server`, `--budget-file`, and `--allow-errors` to `snapshot` and `diff`, plus `--fail-on-removed` and `--fail-on-modified` to `diff`.
- **Markdown output & NAME column:** Added `--format markdown` for GitHub PR comments and added a `NAME` token column to table and Markdown check reports.
- **Extended schema measurement & hashing:** Measured optional `title`, `outputSchema`, and `annotations` fields, added deterministic 64-bit FNV-1a `contentHash` (`schemaVersion: 2`, backwards-compatible with v1).
- **Rich diff reporting:** Added `serverDeltas` and `content_changed` detection for tools whose descriptions or schemas changed without changing token count.
- **Config auto-discovery:** Added `.vscode/mcp.json` to default MCP config discovery.
- **Release optimizations & metadata:** Added crates.io metadata, `tokio` `sync` feature, and `[profile.release]` (`lto`, `codegen-units = 1`, `strip`).
- **Expanded unit test suite:** Added unit tests across `stdio.rs`, `redact.rs`, `model.rs`, `measure.rs`, `diff.rs`, `config/mod.rs`, `config/mcp_json.rs`, `output/table.rs`, `output/markdown.rs`, and `main.rs`.

## [0.1.0] — 2026-12-28

### Added
- Single-binary Rust CLI with `check`, `inspect`, `snapshot`, and `diff` subcommands.
- Tolerant MCP config discovery (`.mcp.json`, `mcp.json`, `.cursor/mcp.json`) supporting both `mcpServers` and VS Code `servers` schemas.
- Read-only `stdio` MCP client (`initialize`, `notifications/initialized`, paginated `tools/list`) with bounded timeouts and stderr capture on errors/timeouts.
- Canonical sorted-key compact JSON serialization for deterministic schema token counts.
- Pluggable tokenizers: `cl100k_base` (default), `o200k_base`, and `approx`.
- Policy file support (`.mcp-budget.json`) for global, per-server, and ignore rules.
- Table and JSON output formats with CI exit codes (`0` OK, `1` policy failure, `2` runtime error).
- Secret scrubbing for environment variable values in error output.
- Cross-platform install scripts (`scripts/install.sh`, `scripts/install.ps1`) and GitHub Actions CI/release workflows.
