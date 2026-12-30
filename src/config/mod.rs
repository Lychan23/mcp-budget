use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::BudgetPolicy;

pub mod mcp_json;

const DEFAULT_MCP_CANDIDATES: &[&str] = &[
    ".mcp.json",
    "mcp.json",
    ".cursor/mcp.json",
    ".vscode/mcp.json",
];
const DEFAULT_POLICY_PATH: &str = ".mcp-budget.json";

pub fn discover_mcp_config(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        if !path.exists() {
            anyhow::bail!("MCP config not found: {}", path.display());
        }
        return Ok(path.to_path_buf());
    }

    discover_mcp_config_in(Path::new("."))
}

fn discover_mcp_config_in(base: &Path) -> Result<PathBuf> {
    for candidate in DEFAULT_MCP_CANDIDATES {
        let p = base.join(candidate);
        if p.exists() {
            return Ok(p);
        }
    }

    anyhow::bail!(
        "no MCP config found in {} (checked: {}). Pass --config <path>",
        base.display(),
        DEFAULT_MCP_CANDIDATES.join(", ")
    )
}

pub fn load_budget_policy(explicit: Option<&Path>) -> Result<BudgetPolicy> {
    let path = match explicit {
        Some(p) => {
            if !p.exists() {
                anyhow::bail!("budget policy file not found: {}", p.display());
            }
            p.to_path_buf()
        }
        None => {
            let p = Path::new(DEFAULT_POLICY_PATH);
            if !p.exists() {
                return Ok(BudgetPolicy::default());
            }
            p.to_path_buf()
        }
    };

    let raw = fs::read_to_string(&path)
        .with_context(|| format!("failed to read budget policy {}", path.display()))?;
    serde_json::from_str(&raw)
        .with_context(|| format!("invalid JSON in budget policy {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mcp_budget_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovers_vscode_mcp_json() {
        let dir = make_temp_dir("vscode");
        let vscode = dir.join(".vscode");
        fs::create_dir_all(&vscode).unwrap();
        let config_path = vscode.join("mcp.json");
        fs::write(&config_path, r#"{"servers":{}}"#).unwrap();

        let found = discover_mcp_config_in(&dir).unwrap();
        assert_eq!(found, config_path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefers_dot_mcp_json_over_vscode() {
        let dir = make_temp_dir("priority");
        let vscode = dir.join(".vscode");
        fs::create_dir_all(&vscode).unwrap();
        fs::write(vscode.join("mcp.json"), r#"{"servers":{}}"#).unwrap();
        let root_cfg = dir.join(".mcp.json");
        fs::write(&root_cfg, r#"{"mcpServers":{}}"#).unwrap();

        let found = discover_mcp_config_in(&dir).unwrap();
        assert_eq!(found, root_cfg);
        let _ = fs::remove_dir_all(&dir);
    }
}
