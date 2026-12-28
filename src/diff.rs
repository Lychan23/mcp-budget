use std::collections::BTreeSet;

use serde::Serialize;

use crate::model::Snapshot;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDelta {
    pub server: String,
    pub tool: String,
    pub before_tokens: usize,
    pub after_tokens: usize,
    pub delta: isize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffReport {
    pub tokenizer: String,
    pub before_total: usize,
    pub after_total: usize,
    pub total_delta: isize,
    pub added_tools: Vec<ToolDelta>,
    pub removed_tools: Vec<ToolDelta>,
    pub changed_tools: Vec<ToolDelta>,
}

pub fn compare_snapshots(baseline: &Snapshot, current: &Snapshot) -> DiffReport {
    let mut server_names = BTreeSet::new();
    server_names.extend(baseline.servers.keys().cloned());
    server_names.extend(current.servers.keys().cloned());

    let mut added_tools = Vec::new();
    let mut removed_tools = Vec::new();
    let mut changed_tools = Vec::new();

    for server in server_names {
        let before_tools = baseline
            .servers
            .get(&server)
            .map(|s| &s.tools);
        let after_tools = current
            .servers
            .get(&server)
            .map(|s| &s.tools);

        let mut tool_names = BTreeSet::new();
        if let Some(m) = before_tools {
            tool_names.extend(m.keys().cloned());
        }
        if let Some(m) = after_tools {
            tool_names.extend(m.keys().cloned());
        }

        for tool in tool_names {
            let before = before_tools.and_then(|m| m.get(&tool)).map(|t| t.total_tokens);
            let after = after_tools.and_then(|m| m.get(&tool)).map(|t| t.total_tokens);

            match (before, after) {
                (None, Some(a)) => added_tools.push(ToolDelta {
                    server: server.clone(),
                    tool,
                    before_tokens: 0,
                    after_tokens: a,
                    delta: a as isize,
                }),
                (Some(b), None) => removed_tools.push(ToolDelta {
                    server: server.clone(),
                    tool,
                    before_tokens: b,
                    after_tokens: 0,
                    delta: -(b as isize),
                }),
                (Some(b), Some(a)) if a != b => changed_tools.push(ToolDelta {
                    server: server.clone(),
                    tool,
                    before_tokens: b,
                    after_tokens: a,
                    delta: a as isize - b as isize,
                }),
                _ => {}
            }
        }
    }

    changed_tools.sort_by(|a, b| b.delta.abs().cmp(&a.delta.abs()));

    DiffReport {
        tokenizer: current.tokenizer.clone(),
        before_total: baseline.total_tokens,
        after_total: current.total_tokens,
        total_delta: current.total_tokens as isize - baseline.total_tokens as isize,
        added_tools,
        removed_tools,
        changed_tools,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SnapshotServer, SnapshotTool};
    use std::collections::BTreeMap;

    fn snap_with(tokens: usize) -> Snapshot {
        let mut tools = BTreeMap::new();
        tools.insert(
            "ping".to_string(),
            SnapshotTool {
                total_tokens: tokens,
                name_tokens: 1,
                description_tokens: tokens.saturating_sub(1),
                schema_tokens: 0,
            },
        );
        let mut servers = BTreeMap::new();
        servers.insert(
            "demo".to_string(),
            SnapshotServer {
                total_tokens: tokens,
                tool_count: 1,
                tools,
            },
        );
        Snapshot {
            schema_version: 1,
            tokenizer: "approx".to_string(),
            total_tokens: tokens,
            servers,
        }
    }

    #[test]
    fn computes_positive_delta() {
        let report = compare_snapshots(&snap_with(10), &snap_with(25));
        assert_eq!(report.total_delta, 15);
        assert_eq!(report.changed_tools.len(), 1);
        assert_eq!(report.changed_tools[0].delta, 15);
    }
}
