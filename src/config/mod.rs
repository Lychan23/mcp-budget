use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::BudgetPolicy;

pub mod mcp_json;

const DEFAULT_MCP_CANDIDATES: &[&str] = &[".mcp.json", "mcp.json", ".cursor/mcp.json"];
const DEFAULT_POLICY_PATH: &str = ".mcp-budget.json";

pub fn discover_mcp_config(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        if !path.exists() {
            anyhow::bail!("MCP config not found: {}", path.display());
        }
        return Ok(path.to_path_buf());
    }

    for candidate in DEFAULT_MCP_CANDIDATES {
        let p = Path::new(candidate);
        if p.exists() {
            return Ok(p.to_path_buf());
        }
    }

    anyhow::bail!(
        "no MCP config found in current directory (checked: {}). Pass --config <path>",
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
