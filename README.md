# mcp-budget

Measure the **exact context-window token cost** of your MCP servers—per server and per tool—and fail CI when an upstream MCP update silently inflates your tool schemas.

- **Single binary** built in Rust — fast, tiny, zero database, zero daemon.
- **Read-only by design** — only sends `initialize`, `notifications/initialized`, and `tools/list`. Never calls tools.
- **Deterministic counts** — canonical sorted-key compact JSON before tokenizing.
- **CI-ready** — JSON output, snapshot lockfiles, diff checks, and clean exit codes (`0` / `1` / `2`).

## Install

### Windows (PowerShell)
```powershell
irm https://raw.githubusercontent.com/Lychan23/mcp-budget/main/scripts/install.ps1 | iex
```

### macOS & Linux
```bash
curl -fsSL https://raw.githubusercontent.com/Lychan23/mcp-budget/main/scripts/install.sh | sh
```

### From crates.io (once published)
```bash
cargo install mcp-budget
```

### From source
```bash
git clone https://github.com/Lychan23/mcp-budget.git
cd mcp-budget
cargo build --release
```

Prebuilt archives for Windows, macOS (Intel & Apple Silicon), and Linux are also attached to every [GitHub Release](https://github.com/Lychan23/mcp-budget/releases).

## Quickstart

Inspect a single stdio MCP server right away without creating any config file:

```bash
# macOS / Linux
mcp-budget inspect --timeout 60 -- npx -y @modelcontextprotocol/server-filesystem .

# Windows (use npx.cmd)
mcp-budget inspect --timeout 60 -- npx.cmd -y @modelcontextprotocol/server-filesystem .
```

Scan all servers in your project's MCP config (`.mcp.json`, `mcp.json`, or `.cursor/mcp.json`):

```bash
mcp-budget check --max-total 15000 --max-per-server 6000
```

Save a baseline snapshot and catch schema bloat on future upgrades:

```bash
# Save baseline (safe to commit — contains no secrets or env vars)
mcp-budget snapshot --out .mcp-budget.lock.json

# Fail CI if total token growth exceeds 500 or any new tool is added
mcp-budget diff --baseline .mcp-budget.lock.json --max-delta 500 --fail-on-added
```

## Example Output

```text
mcp-budget v0.1.0  (tokenizer: cl100k_base)

SERVER                  TOOLS     SCHEMA       DESC     TOTAL  STATUS
------------------------------------------------------------------------
github                     26      6,420      2,180     8,600  WARN (cap 8,000)
playwright                 21      3,910      1,440     5,350  OK
supabase                   14      2,110        890     3,000  OK
context7                    2        240        190       430  OK
------------------------------------------------------------------------
TOTAL                      63     12,680      4,700    17,380  FAIL (limit: 15,000)

Top 3 heaviest tools:
  1. github::create_pull_request_review  1,120 tokens
  2. github::search_issues  940 tokens
  3. playwright::browser_snapshot  810 tokens
```

## Commands

| Command | Purpose |
| --- | --- |
| `mcp-budget check` | Scan all servers in an MCP config and enforce budgets |
| `mcp-budget inspect -- <cmd...>` | Inspect one stdio MCP server ad-hoc |
| `mcp-budget snapshot` | Write a commit-safe baseline snapshot (`.mcp-budget.lock.json`) |
| `mcp-budget diff` | Compare live tool schemas against a saved baseline |

Use `--format json` on `check`, `inspect`, or `diff` for machine-readable output.

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success — within budget / diff thresholds |
| `1` | Policy failure — budget exceeded or diff regression |
| `2` | Runtime error — invalid config, missing baseline, or unreachable server |

## Documentation

- [Getting Started](docs/getting-started.md)
- [Configuration & Schemas](docs/configuration.md)
- [CI Integration (GitHub Actions)](docs/ci-integration.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Changelog](CHANGELOG.md)

## Current Limitations (v0.1.0)

- Supports `stdio` MCP servers. Streamable HTTP/SSE transport is planned next.

## License

[MIT](LICENSE)
