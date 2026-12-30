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
    pub content_changed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDelta {
    pub server: String,
    pub before_tokens: usize,
    pub after_tokens: usize,
    pub delta: isize,
    pub before_tool_count: usize,
    pub after_tool_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffReport {
    pub tokenizer: String,
    pub before_total: usize,
    pub after_total: usize,
    pub total_delta: isize,
    pub server_deltas: Vec<ServerDelta>,
    pub added_tools: Vec<ToolDelta>,
    pub removed_tools: Vec<ToolDelta>,
    pub changed_tools: Vec<ToolDelta>,
}

pub fn compare_snapshots(baseline: &Snapshot, current: &Snapshot) -> DiffReport {
    let mut server_names = BTreeSet::new();
    server_names.extend(baseline.servers.keys().cloned());
    server_names.extend(current.servers.keys().cloned());

    let mut server_deltas = Vec::new();
    let mut added_tools = Vec::new();
    let mut removed_tools = Vec::new();
    let mut changed_tools = Vec::new();

    for server in server_names {
        let before_server = baseline.servers.get(&server);
        let after_server = current.servers.get(&server);

        let before_tokens = before_server.map_or(0, |s| s.total_tokens);
        let after_tokens = after_server.map_or(0, |s| s.total_tokens);
        let before_tool_count = before_server.map_or(0, |s| s.tool_count);
        let after_tool_count = after_server.map_or(0, |s| s.tool_count);

        if before_tokens != after_tokens
            || before_tool_count != after_tool_count
            || before_server.is_none()
            || after_server.is_none()
        {
            server_deltas.push(ServerDelta {
                server: server.clone(),
                before_tokens,
                after_tokens,
                delta: after_tokens as isize - before_tokens as isize,
                before_tool_count,
                after_tool_count,
            });
        }

        let before_tools = before_server.map(|s| &s.tools);
        let after_tools = after_server.map(|s| &s.tools);

        let mut tool_names = BTreeSet::new();
        if let Some(m) = before_tools {
            tool_names.extend(m.keys().cloned());
        }
        if let Some(m) = after_tools {
            tool_names.extend(m.keys().cloned());
        }

        for tool in tool_names {
            let before = before_tools.and_then(|m| m.get(&tool));
            let after = after_tools.and_then(|m| m.get(&tool));

            match (before, after) {
                (None, Some(a)) => added_tools.push(ToolDelta {
                    server: server.clone(),
                    tool,
                    before_tokens: 0,
                    after_tokens: a.total_tokens,
                    delta: a.total_tokens as isize,
                    content_changed: true,
                }),
                (Some(b), None) => removed_tools.push(ToolDelta {
                    server: server.clone(),
                    tool,
                    before_tokens: b.total_tokens,
                    after_tokens: 0,
                    delta: -(b.total_tokens as isize),
                    content_changed: true,
                }),
                (Some(b), Some(a)) => {
                    let hash_changed = match (&b.content_hash, &a.content_hash) {
                        (Some(bh), Some(ah)) => bh != ah,
                        _ => false,
                    };
                    if a.total_tokens != b.total_tokens || hash_changed {
                        changed_tools.push(ToolDelta {
                            server: server.clone(),
                            tool,
                            before_tokens: b.total_tokens,
                            after_tokens: a.total_tokens,
                            delta: a.total_tokens as isize - b.total_tokens as isize,
                            content_changed: hash_changed || a.total_tokens != b.total_tokens,
                        });
                    }
                }
                (None, None) => {}
            }
        }
    }

    changed_tools.sort_by(|a, b| {
        b.delta
            .abs()
            .cmp(&a.delta.abs())
            .then_with(|| a.server.cmp(&b.server))
            .then_with(|| a.tool.cmp(&b.tool))
    });

    DiffReport {
        tokenizer: current.tokenizer.clone(),
        before_total: baseline.total_tokens,
        after_total: current.total_tokens,
        total_delta: current.total_tokens as isize - baseline.total_tokens as isize,
        server_deltas,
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

    fn snap_with(tokens: usize, hash: Option<&str>) -> Snapshot {
        let mut tools = BTreeMap::new();
        tools.insert(
            "ping".to_string(),
            SnapshotTool {
                total_tokens: tokens,
                name_tokens: 1,
                description_tokens: tokens.saturating_sub(1),
                schema_tokens: 0,
                content_hash: hash.map(ToOwned::to_owned),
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
            schema_version: 2,
            tokenizer: "approx".to_string(),
            total_tokens: tokens,
            servers,
        }
    }

    #[test]
    fn computes_positive_delta_and_server_delta() {
        let report = compare_snapshots(&snap_with(10, Some("aaa")), &snap_with(25, Some("bbb")));
        assert_eq!(report.total_delta, 15);
        assert_eq!(report.changed_tools.len(), 1);
        assert_eq!(report.changed_tools[0].delta, 15);
        assert!(report.changed_tools[0].content_changed);
        assert_eq!(report.server_deltas.len(), 1);
        assert_eq!(report.server_deltas[0].server, "demo");
        assert_eq!(report.server_deltas[0].delta, 15);
    }

    #[test]
    fn detects_content_change_with_identical_token_count() {
        let report = compare_snapshots(&snap_with(10, Some("aaa")), &snap_with(10, Some("bbb")));
        assert_eq!(report.total_delta, 0);
        assert_eq!(report.changed_tools.len(), 1);
        assert_eq!(report.changed_tools[0].delta, 0);
        assert!(report.changed_tools[0].content_changed);
        assert!(report.server_deltas.is_empty());
    }

    #[test]
    fn ignores_missing_hash_on_v1_baseline() {
        let report = compare_snapshots(&snap_with(10, None), &snap_with(10, Some("bbb")));
        assert!(report.changed_tools.is_empty());
        assert!(report.added_tools.is_empty());
        assert!(report.removed_tools.is_empty());
    }

    #[test]
    fn tracks_added_and_removed_tools() {
        let before = snap_with(10, Some("aaa"));
        let mut after = snap_with(10, Some("aaa"));
        after.servers.get_mut("demo").unwrap().tools.remove("ping");
        after.servers.get_mut("demo").unwrap().tools.insert(
            "pong".to_string(),
            SnapshotTool {
                total_tokens: 12,
                name_tokens: 1,
                description_tokens: 5,
                schema_tokens: 6,
                content_hash: Some("ccc".to_string()),
            },
        );
        after.servers.get_mut("demo").unwrap().total_tokens = 12;
        after.total_tokens = 12;

        let report = compare_snapshots(&before, &after);
        assert_eq!(report.added_tools.len(), 1);
        assert_eq!(report.added_tools[0].tool, "pong");
        assert_eq!(report.removed_tools.len(), 1);
        assert_eq!(report.removed_tools[0].tool, "ping");
    }
}
