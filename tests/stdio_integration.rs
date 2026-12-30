use std::io::{self, BufRead, Write};
use std::process::Command;

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_mcp-budget");

/// Self-invoked mock stdio MCP server so integration tests run identically on
/// Windows, macOS, and Linux with no external Python/Node/shell dependency.
#[test]
fn mock_stdio_server_helper() {
    let Ok(mode) = std::env::var("MCP_BUDGET_MOCK_MODE") else {
        return;
    };

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(raw) = line else {
            break;
        };
        let Ok(msg) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let id = msg.get("id").cloned();

        let response = match method {
            "initialize" => id.map(|id| {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": "2024-11-05",
                        "capabilities": {},
                        "serverInfo": { "name": "mock-mcp", "version": "0.1.0" }
                    }
                })
            }),
            "notifications/initialized" => None,
            "tools/list" => {
                let cursor = msg
                    .get("params")
                    .and_then(|p| p.get("cursor"))
                    .and_then(Value::as_str);

                let result = match (mode.as_str(), cursor) {
                    ("paginate", None) => json!({
                        "tools": [{
                            "name": "search",
                            "title": "Search Docs",
                            "description": "Find matching documentation entries.",
                            "inputSchema": { "type": "object", "properties": { "q": { "type": "string" } } },
                            "outputSchema": { "type": "object", "properties": { "hits": { "type": "array" } } },
                            "annotations": { "readOnlyHint": true }
                        }],
                        "nextCursor": "page-2"
                    }),
                    ("paginate", Some("page-2")) => json!({
                        "tools": [{
                            "name": "ping",
                            "description": "Check server health.",
                            "inputSchema": { "type": "object" }
                        }]
                    }),
                    ("cycle", None) => json!({
                        "tools": [{ "name": "a", "description": "first" }],
                        "nextCursor": "loop"
                    }),
                    ("cycle", Some("loop")) => json!({
                        "tools": [{ "name": "b", "description": "second" }],
                        "nextCursor": "loop"
                    }),
                    _ => json!({ "tools": [] }),
                };

                id.map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": result }))
            }
            _ => None,
        };

        if let Some(payload) = response {
            let _ = writeln!(stdout, "{payload}");
            let _ = stdout.flush();
        }
    }
}

#[test]
fn inspect_paginates_and_outputs_content_hashes() {
    let self_exe = std::env::current_exe().unwrap();
    let output = Command::new(BIN)
        .env("MCP_BUDGET_MOCK_MODE", "paginate")
        .args([
            "inspect",
            "--tokenizer",
            "approx",
            "--format",
            "json",
            "--timeout",
            "10",
            "--",
        ])
        .arg(self_exe)
        .args(["--exact", "mock_stdio_server_helper", "--nocapture"])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["totalStatus"], "OK");
    let server = &report["servers"][0];
    assert_eq!(server["toolCount"], 2);
    assert!(server["tools"][0]["contentHash"].as_str().is_some());
    assert!(server["tools"][1]["contentHash"].as_str().is_some());
}

#[test]
fn inspect_detects_pagination_cycle() {
    let self_exe = std::env::current_exe().unwrap();
    let output = Command::new(BIN)
        .env("MCP_BUDGET_MOCK_MODE", "cycle")
        .args([
            "inspect",
            "--tokenizer",
            "approx",
            "--format",
            "json",
            "--timeout",
            "10",
            "--",
        ])
        .arg(self_exe)
        .args(["--exact", "mock_stdio_server_helper", "--nocapture"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cycle"), "unexpected stdout: {stdout}");
}
