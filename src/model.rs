use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SNAPSHOT_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone)]
pub enum ServerSpec {
    Stdio {
        command: String,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    },
    #[allow(dead_code)]
    Http { url: String },
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawTool {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "inputSchema", default)]
    pub input_schema: Option<Value>,
    #[serde(rename = "outputSchema", default)]
    pub output_schema: Option<Value>,
    #[serde(default)]
    pub annotations: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolCost {
    pub name: String,
    pub total_tokens: usize,
    pub name_tokens: usize,
    pub description_tokens: usize,
    pub schema_tokens: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum BudgetStatus {
    Ok,
    Warn,
    Fail,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerReport {
    pub name: String,
    pub tool_count: usize,
    pub schema_tokens: usize,
    pub description_tokens: usize,
    pub name_tokens: usize,
    pub total_tokens: usize,
    pub budget_limit: Option<usize>,
    pub status: BudgetStatus,
    pub error: Option<String>,
    pub tools: Vec<ToolCost>,
}

impl ServerReport {
    pub fn from_tools(name: &str, mut tools: Vec<ToolCost>) -> Self {
        tools.sort_by(|a, b| {
            b.total_tokens
                .cmp(&a.total_tokens)
                .then_with(|| a.name.cmp(&b.name))
        });
        let schema_tokens = tools.iter().map(|t| t.schema_tokens).sum();
        let description_tokens = tools.iter().map(|t| t.description_tokens).sum();
        let name_tokens = tools.iter().map(|t| t.name_tokens).sum();
        let total_tokens = tools.iter().map(|t| t.total_tokens).sum();
        Self {
            name: name.to_string(),
            tool_count: tools.len(),
            schema_tokens,
            description_tokens,
            name_tokens,
            total_tokens,
            budget_limit: None,
            status: BudgetStatus::Ok,
            error: None,
            tools,
        }
    }

    pub fn with_error(name: &str, message: String) -> Self {
        Self {
            name: name.to_string(),
            tool_count: 0,
            schema_tokens: 0,
            description_tokens: 0,
            name_tokens: 0,
            total_tokens: 0,
            budget_limit: None,
            status: BudgetStatus::Error,
            error: Some(message),
            tools: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetReport {
    pub tokenizer: String,
    pub total_tokens: usize,
    pub max_total: Option<usize>,
    pub total_status: BudgetStatus,
    pub servers: Vec<ServerReport>,
    #[serde(skip_serializing)]
    pub top_tools_limit: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetPolicy {
    pub tokenizer: Option<String>,
    pub max_total: Option<usize>,
    pub max_per_server: Option<usize>,
    pub warn_ratio: Option<f64>,
    #[serde(default)]
    pub servers: BTreeMap<String, ServerBudgetRule>,
    #[serde(default)]
    pub ignore: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerBudgetRule {
    pub max_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schema_version: u32,
    pub tokenizer: String,
    pub total_tokens: usize,
    pub servers: BTreeMap<String, SnapshotServer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotServer {
    pub total_tokens: usize,
    pub tool_count: usize,
    pub tools: BTreeMap<String, SnapshotTool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotTool {
    pub total_tokens: usize,
    pub name_tokens: usize,
    pub description_tokens: usize,
    pub schema_tokens: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

impl Snapshot {
    pub fn from_reports(tokenizer: &str, reports: &[ServerReport]) -> Self {
        let mut servers = BTreeMap::new();
        let mut total_tokens = 0usize;

        for report in reports {
            total_tokens += report.total_tokens;
            let mut tools = BTreeMap::new();
            for tool in &report.tools {
                tools.insert(
                    tool.name.clone(),
                    SnapshotTool {
                        total_tokens: tool.total_tokens,
                        name_tokens: tool.name_tokens,
                        description_tokens: tool.description_tokens,
                        schema_tokens: tool.schema_tokens,
                        content_hash: tool.content_hash.clone(),
                    },
                );
            }
            servers.insert(
                report.name.clone(),
                SnapshotServer {
                    total_tokens: report.total_tokens,
                    tool_count: report.tool_count,
                    tools,
                },
            );
        }

        Self {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            tokenizer: tokenizer.to_string(),
            total_tokens,
            servers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_v1_snapshot_without_content_hash() {
        let v1_json = r#"{
            "schemaVersion": 1,
            "tokenizer": "cl100k_base",
            "totalTokens": 12,
            "servers": {
                "demo": {
                    "totalTokens": 12,
                    "toolCount": 1,
                    "tools": {
                        "ping": {
                            "totalTokens": 12,
                            "nameTokens": 1,
                            "descriptionTokens": 5,
                            "schemaTokens": 6
                        }
                    }
                }
            }
        }"#;
        let snap: Snapshot = serde_json::from_str(v1_json).unwrap();
        assert_eq!(snap.schema_version, 1);
        assert_eq!(snap.servers["demo"].tools["ping"].content_hash, None);
    }

    #[test]
    fn snapshot_from_reports_sets_schema_version_2_and_hash() {
        let report = ServerReport::from_tools(
            "demo",
            vec![ToolCost {
                name: "ping".to_string(),
                total_tokens: 10,
                name_tokens: 1,
                description_tokens: 4,
                schema_tokens: 5,
                content_hash: Some("0123456789abcdef".to_string()),
            }],
        );
        let snap = Snapshot::from_reports("approx", &[report]);
        assert_eq!(snap.schema_version, 2);
        assert_eq!(
            snap.servers["demo"].tools["ping"].content_hash.as_deref(),
            Some("0123456789abcdef")
        );
    }

    #[test]
    fn server_report_sorts_heaviest_first_then_name() {
        let report = ServerReport::from_tools(
            "demo",
            vec![
                ToolCost {
                    name: "zeta".to_string(),
                    total_tokens: 10,
                    name_tokens: 1,
                    description_tokens: 4,
                    schema_tokens: 5,
                    content_hash: None,
                },
                ToolCost {
                    name: "alpha".to_string(),
                    total_tokens: 10,
                    name_tokens: 1,
                    description_tokens: 4,
                    schema_tokens: 5,
                    content_hash: None,
                },
                ToolCost {
                    name: "big".to_string(),
                    total_tokens: 25,
                    name_tokens: 1,
                    description_tokens: 9,
                    schema_tokens: 15,
                    content_hash: None,
                },
            ],
        );
        let names: Vec<&str> = report.tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["big", "alpha", "zeta"]);
        assert_eq!(report.total_tokens, 45);
    }
}
