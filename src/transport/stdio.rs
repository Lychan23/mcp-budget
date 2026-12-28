use std::collections::BTreeMap;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use crate::model::RawTool;
use crate::transport::McpClient;

const PROTOCOL_VERSION: &str = "2024-11-05";

pub struct StdioClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr_task: Option<tokio::task::JoinHandle<String>>,
    next_id: u64,
}

impl StdioClient {
    /// Spawns a stdio MCP server directly (no shell interpolation) and sends
    /// read-only `initialize` + `notifications/initialized`.
    pub async fn connect(
        command: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Self> {
        let mut cmd = Command::new(command);
        cmd.args(args)
            .envs(env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn command `{command}`"))?;

        let stdin = child.stdin.take().context("missing child stdin")?;
        let stdout = child.stdout.take().context("missing child stdout")?;
        let stderr = child.stderr.take().context("missing child stderr")?;

        let stderr_handle = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            let _ = reader.read_to_end(&mut buf).await;
            let text = String::from_utf8_lossy(&buf).trim().to_string();
            const MAX_LEN: usize = 1024;
            if text.len() > MAX_LEN {
                format!("...{}", &text[text.len() - MAX_LEN..])
            } else {
                text
            }
        });

        let mut client = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            stderr_task: Some(stderr_handle),
            next_id: 1,
        };

        let init_params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "mcp-budget",
                "version": env!("CARGO_PKG_VERSION")
            }
        });

        let _ = client.request("initialize", init_params, timeout).await?;
        client
            .notify("notifications/initialized", json!({}))
            .await?;

        Ok(client)
    }

    async fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        let mut line = serde_json::to_string(&payload)?;
        line.push('\n');

        let res = tokio::time::timeout(timeout, async {
            self.stdin.write_all(line.as_bytes()).await?;
            self.stdin.flush().await?;
            self.read_response_for_id(id).await
        })
        .await;

        match res {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(err)) => {
                let stderr = self.drain_stderr().await;
                if stderr.is_empty() {
                    Err(err)
                } else {
                    Err(anyhow::anyhow!("{err} (stderr: {stderr})"))
                }
            }
            Err(_) => {
                let stderr = self.drain_stderr().await;
                if stderr.is_empty() {
                    anyhow::bail!("timeout waiting for `{method}` response");
                }
                anyhow::bail!("timeout waiting for `{method}` response (stderr: {stderr})");
            }
        }
    }

    async fn drain_stderr(&mut self) -> String {
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
        if let Some(handle) = self.stderr_task.take() {
            tokio::time::timeout(Duration::from_secs(1), handle)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default()
        } else {
            String::new()
        }
    }

    async fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        let mut line = serde_json::to_string(&payload)?;
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn read_response_for_id(&mut self, target_id: u64) -> Result<Value> {
        let mut buf = String::new();
        loop {
            buf.clear();
            let bytes = self.stdout.read_line(&mut buf).await?;
            if bytes == 0 {
                anyhow::bail!("MCP server closed stdout unexpectedly");
            }

            let trimmed = buf.trim();
            if trimmed.is_empty() {
                continue;
            }

            let msg: Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(_) => continue, // Ignore stray non-JSON stdout lines
            };

            // Skip server-initiated notifications without matching id
            let msg_id = msg.get("id").and_then(Value::as_u64);
            if msg_id != Some(target_id) {
                continue;
            }

            if let Some(err) = msg.get("error") {
                anyhow::bail!("MCP error response: {err}");
            }

            return msg
                .get("result")
                .cloned()
                .context("MCP response missing `result` field");
        }
    }
}

impl McpClient for StdioClient {
    async fn list_tools(&mut self, timeout: Duration) -> Result<Vec<RawTool>> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;

        loop {
            let params = match &cursor {
                Some(c) => json!({ "cursor": c }),
                None => json!({}),
            };

            let result = self.request("tools/list", params, timeout).await?;
            let page_tools = result
                .get("tools")
                .cloned()
                .context("tools/list response missing `tools` array")?;
            let mut parsed: Vec<RawTool> = serde_json::from_value(page_tools)?;
            tools.append(&mut parsed);

            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            if cursor.is_none() {
                break;
            }
        }

        Ok(tools)
    }

    async fn close(&mut self) -> Result<()> {
        let _ = self.stdin.shutdown().await;
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
        Ok(())
    }
}
