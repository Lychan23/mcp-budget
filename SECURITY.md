# Security Policy

## Safety Guarantees

`mcp-budget` is designed to be safe to run against real MCP configurations:

- **Read-only MCP protocol:** Only sends `initialize`, `notifications/initialized`, and `tools/list`. It never calls `tools/call` or mutates remote/local resources.
- **No shell interpolation:** Child processes are spawned directly using `tokio::process::Command::new(command).args(args)`.
- **Secret redaction:** Environment variable values configured for a server are passed only to that child process and scrubbed (`[REDACTED]`) from error output.
- **Commit-safe snapshots:** `.mcp-budget.lock.json` stores only server names, tool names, and token counts—never commands, args, env vars, URLs, or auth headers.
- **No telemetry:** Nothing is sent over the network by `mcp-budget` itself.

## Reporting a Vulnerability

Please do **not** open a public issue for security vulnerabilities. Report them privately via GitHub Security Advisories on this repository with steps to reproduce and the affected version.
