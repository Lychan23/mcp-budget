# Changelog

All notable changes to this project will be documented in this file.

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
