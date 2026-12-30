# CI Integration

Use `mcp-budget` in CI to catch silent schema bloat whenever an MCP server version or config changes.

## GitHub Actions Example

Save this as `.github/workflows/mcp-budget.yml` in the repo that holds your `mcp.json`:

```yaml
name: MCP Budget Check

on:
  pull_request:
    paths:
      - ".mcp.json"
      - "mcp.json"
      - ".cursor/mcp.json"
      - ".vscode/mcp.json"
      - ".mcp-budget.json"
      - ".mcp-budget.lock.json"

jobs:
  budget:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - uses: actions/setup-node@v4
        with:
          node-version: "22"

      - name: Install mcp-budget
        run: curl -fsSL https://raw.githubusercontent.com/Lychan23/mcp-budget/master/scripts/install.sh | sh

      - name: Check total & per-server budgets
        run: mcp-budget check --timeout 60 --concurrency 4

      - name: Diff against baseline lockfile
        run: mcp-budget diff --baseline .mcp-budget.lock.json --max-delta 250 --fail-on-removed --timeout 60
```

## Markdown Output for PR Comments

Use `--format markdown` to generate a ready-to-post GitHub PR comment or write straight to the Actions job summary:

```bash
mcp-budget diff --baseline .mcp-budget.lock.json --format markdown >> "$GITHUB_STEP_SUMMARY"
```

## JSON Output in Scripts

Pass `--format json` to parse exact counts with `jq`:

```bash
mcp-budget check --format json | jq '{total: .totalTokens, status: .totalStatus}'
```

## Tips

- Pin MCP package versions in `mcp.json` (instead of `@latest`) for reproducible CI checks.
- Pass `--allow-errors` if a server requires developer-only local credentials that aren't present in CI.
- Pass `--fail-on-modified` to catch reworded tool descriptions or schema edits even when total token counts stay identical.
