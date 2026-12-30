use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::model::ServerSpec;

#[derive(Debug, Deserialize)]
struct RawMcpConfig {
    #[serde(rename = "mcpServers")]
    mcp_servers: Option<BTreeMap<String, RawServerEntry>>,
    servers: Option<BTreeMap<String, RawServerEntry>>,
}

#[derive(Debug, Deserialize)]
struct RawServerEntry {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    url: Option<String>,
}

/// Parses Claude/Cursor (`mcpServers`) and VS Code (`servers`) MCP config files.
pub fn load_servers(path: &Path) -> Result<BTreeMap<String, ServerSpec>> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read MCP config {}", path.display()))?;
    parse_servers_json(&raw)
        .with_context(|| format!("failed to parse MCP config {}", path.display()))
}

pub fn parse_servers_json(raw: &str) -> Result<BTreeMap<String, ServerSpec>> {
    let parsed: RawMcpConfig = serde_json::from_str(raw)?;
    let map = parsed.mcp_servers.or(parsed.servers).unwrap_or_default();

    let mut out = BTreeMap::new();
    for (name, entry) in map {
        if let Some(command) = entry.command {
            out.insert(
                name,
                ServerSpec::Stdio {
                    command,
                    args: entry.args,
                    env: entry.env,
                },
            );
        } else if let Some(url) = entry.url {
            out.insert(name, ServerSpec::Http { url });
        } else {
            anyhow::bail!("server `{name}` must define either `command` or `url`");
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mcp_servers_key() {
        let json = r#"{
            "mcpServers": {
                "demo": { "command": "npx", "args": ["-y", "demo-server"] }
            }
        }"#;
        let servers = parse_servers_json(json).unwrap();
        assert_eq!(servers.len(), 1);
        assert!(matches!(
            servers.get("demo"),
            Some(ServerSpec::Stdio { .. })
        ));
    }

    #[test]
    fn parses_vscode_servers_key() {
        let json = r#"{
            "servers": {
                "remote": { "url": "https://example.com/mcp" }
            }
        }"#;
        let servers = parse_servers_json(json).unwrap();
        assert!(matches!(
            servers.get("remote"),
            Some(ServerSpec::Http { .. })
        ));
    }

    #[test]
    fn rejects_server_without_command_or_url() {
        let json = r#"{
            "mcpServers": {
                "broken": { "args": ["--flag"] }
            }
        }"#;
        let err = parse_servers_json(json).unwrap_err();
        assert!(err.to_string().contains("broken"));
    }

    #[test]
    fn handles_empty_config_object() {
        let servers = parse_servers_json("{}").unwrap();
        assert!(servers.is_empty());
    }
}
