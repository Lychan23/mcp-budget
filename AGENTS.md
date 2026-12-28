# AGENTS.md — `mcp-budget`

Follow these rules whenever modifying this repository.

## Source of Truth
- Public docs: `docs/getting-started.md`, `docs/configuration.md`, `docs/ci-integration.md`
- Local planning drafts (gitignored): `.plans/`

## Hard Rules
1. **Read-only MCP protocol only:** Never call `tools/call`. Only send `initialize`, `notifications/initialized`, and `tools/list`.
2. **Never leak secrets:** Never print env values, API keys, or `Authorization` headers in stdout, stderr, snapshots, or JSON output. Pass secrets through `redact::scrub_secrets` before formatting errors.
3. **No shell interpolation:** Spawn stdio MCP servers directly with `tokio::process::Command::new(cmd).args(args)`.
4. **Canonical JSON serialization:** Always sort object keys and use compact JSON (no whitespace) before tokenizing `inputSchema` so counts are deterministic across runs.
5. **Exit code contract:**
   - `0` = all checks within budget / diff thresholds
   - `1` = policy violation (budget exceeded or diff regression)
   - `2` = runtime error (invalid config, missing baseline, unreachable server unless `--allow-errors`)
6. **Keep it minimal:** No database, no daemon, no telemetry, no auto-editing of user `mcp.json` files.
