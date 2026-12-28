# Contributing to `mcp-budget`

Thanks for helping keep MCP tool schemas lean and fast!

## Local Setup

Requirements:
- Rust (stable toolchain via [rustup](https://rustup.rs/))

```bash
cargo test
cargo build --release
```

## Project Structure

- `src/main.rs` — CLI entry point and exit-code handling (`0` / `1` / `2`)
- `src/cli.rs` — `clap` subcommands and flags
- `src/config/` — MCP config auto-discovery (`mcpServers` and `servers`) and policy loading
- `src/transport/` — Read-only MCP client transports (`stdio`)
- `src/token/` — Canonical JSON serialization and tokenizers (`cl100k_base`, `o200k_base`, `approx`)
- `src/diff.rs` — Baseline snapshot comparison
- `src/output/` — Terminal table and JSON renderers
- `src/redact.rs` — Secret scrubbing for error output

## Guidelines

1. **Keep MCP interactions read-only.** Never send `tools/call`.
2. **Never leak secrets.** Pass any server-originated error strings through `redact::scrub_secrets` before displaying them.
3. **Avoid shell interpolation.** Always launch stdio servers directly via `Command::new(cmd).args(args)`.
4. **Add unit tests** for parser, serializer, diff, or redaction changes.
5. **Run checks before opening a PR:**
   ```bash
   cargo fmt --check
   cargo clippy --all-targets
   cargo test
   ```
