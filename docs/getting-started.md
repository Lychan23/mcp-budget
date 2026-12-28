# Getting Started

This guide walks through installing `mcp-budget` and auditing your first MCP server in under a minute.

## 1. Install

Pick whichever method fits your environment:

- **Windows (PowerShell):**
  ```powershell
  irm https://raw.githubusercontent.com/Lychan23/mcp-budget/main/scripts/install.ps1 | iex
  ```
- **macOS & Linux:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Lychan23/mcp-budget/main/scripts/install.sh | sh
  ```
- **Cargo:**
  ```bash
  cargo install mcp-budget
  ```

Verify the install:

```bash
mcp-budget --version
```

## 2. Inspect a Single Server

You don't need a config file to try it—pass the server launch command after `--`:

```bash
# macOS / Linux
mcp-budget inspect -- npx -y @modelcontextprotocol/server-filesystem .

# Windows (npx is a .cmd shim on Windows)
mcp-budget inspect -- npx.cmd -y @modelcontextprotocol/server-filesystem .
```

**Tip:** On first-time `npx -y` downloads, pass `--timeout 60` so the package has time to download before `initialize` runs.

Use `--tokenizer approx` for an instant `chars / 4` estimate, or `--tokenizer o200k_base` to match newer tokenizers (default: `cl100k_base`).

## 3. Check All Servers in a Project

Run `check` inside any repo containing `.mcp.json`, `mcp.json`, or `.cursor/mcp.json`:

```bash
mcp-budget check
```

Or pass an explicit config path and limits:

```bash
mcp-budget check --config ./mcp.json --max-total 15000 --max-per-server 6000 --top 10
```

## 4. Lock a Baseline and Catch Bloat

Create a commit-safe snapshot of your current token counts:

```bash
mcp-budget snapshot --out .mcp-budget.lock.json
```

Later—after updating an MCP server or editing a tool schema—run `diff`:

```bash
mcp-budget diff --baseline .mcp-budget.lock.json --max-delta 500
```

Add `--fail-on-added` to exit with code `1` whenever a server introduces a brand-new tool.

## Troubleshooting

- **Timeout waiting for `initialize`:** Increase `--timeout 60`. `mcp-budget` automatically prints the last 1 KB of the server's `stderr` on timeouts and disconnects.
- **Command not found on Windows:** Use `npx.cmd` instead of `npx` (or `uvx.exe` if needed).
- **HTTP/SSE server warning:** v0.1.0 currently supports `stdio` servers only.
