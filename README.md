# mcp-budget

Measure the **exact context-window token cost** of your MCP servers—per server and per tool—and fail CI when an upstream MCP update silently inflates your tool schemas.

- **Single binary** built in Rust — fast, tiny, zero database, zero daemon.
- **Read-only by design** — only sends `initialize`, `notifications/initialized`, and `tools/list`. Never calls tools.
- **Deterministic counts & hashes** — canonical sorted-key compact JSON plus a 64-bit FNV-1a `contentHash` to catch reworded schemas even when token counts stay identical.
- **CI-ready** — Table, JSON, and Markdown PR-comment output, snapshot lockfiles (v2, backwards-compatible with v1), concurrent scanning, and clean exit codes (`0` / `1` / `2`).

## Install

### Windows (PowerShell)
```powershell
irm https://raw.githubusercontent.com/Lychan23/mcp-budget/master/scripts/install.ps1 | iex
```

### macOS & Linux
```bash
curl -fsSL https://raw.githubusercontent.com/Lychan23/mcp-budget/master/scripts/install.sh | sh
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

Scan all servers in your project's MCP config (`.mcp.json`, `mcp.json`, `.cursor/mcp.json`, or `.vscode/mcp.json`):

```bash
mcp-budget check --max-total 15000 --max-per-server 6000 --concurrency 4
```

Save a baseline snapshot and catch schema bloat or silent changes on future upgrades:

```bash
# Save baseline (safe to commit — contains no secrets or env vars)
mcp-budget snapshot --out .mcp-budget.lock.json

# Fail CI if total token growth exceeds 500 or tools are added/removed/modified
mcp-budget diff --baseline .mcp-budget.lock.json --max-delta 500 --fail-on-added --fail-on-removed --fail-on-modified
```

## Example Output

```text
mcp-budget v0.1.1  (tokenizer: cl100k_base)

SERVER                  TOOLS    NAME     SCHEMA       DESC     TOTAL  STATUS
--------------------------------------------------------------------------------
github                     26     120      6,300      2,180     8,600  WARN (cap 8,000)
playwright                 21      90      3,820      1,440     5,350  OK
supabase                   14      60      2,050        890     3,000  OK
context7                    2      10        230        190       430  OK
--------------------------------------------------------------------------------
TOTAL                      63     280     12,400      4,700    17,380  FAIL (limit: 15,000)

Top 3 heaviest tools:
  1. github::create_pull_request_review  1,120 tokens
  2. github::search_issues  940 tokens
  3. playwright::browser_snapshot  810 tokens
```

## Commands

| Command | Purpose |
| --- | --- |
| `mcp-budget check` | Scan all servers concurrently and enforce token budgets |
| `mcp-budget inspect -- <cmd...>` | Inspect one stdio MCP server ad-hoc |
| `mcp-budget snapshot` | Write a commit-safe baseline snapshot (`.mcp-budget.lock.json`, schemaVersion 2) |
| `mcp-budget diff` | Compare live tool schemas and content hashes against a saved baseline |

Use `--format json` for machine-readable output or `--format markdown` for GitHub PR comments on `check`, `inspect`, or `diff`.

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

## Current Limitations (v0.1.1)

- Supports `stdio` MCP servers. Streamable HTTP/SSE transport is planned next.

## License

[MIT](LICENSE)
