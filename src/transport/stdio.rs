use std::collections::{BTreeMap, HashSet};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use crate::model::RawTool;
use crate::transport::McpClient;

const PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_STDERR_CAPTURE_BYTES: usize = 64 * 1024;
const MAX_STDERR_DISPLAY_BYTES: usize = 1024;
const MAX_TOOL_PAGES: usize = 100;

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

        let mut child = cmd.spawn().map_err(|err| {
            let is_not_found = err.kind() == std::io::ErrorKind::NotFound;
            anyhow::anyhow!(
                "{}",
                format_spawn_error(command, cfg!(windows), is_not_found, &err.to_string())
            )
        })?;

        let stdin = child.stdin.take().context("missing child stdin")?;
        let stdout = child.stdout.take().context("missing child stdout")?;
        let stderr = child.stderr.take().context("missing child stderr")?;

        let stderr_handle = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut tail = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => append_tail(&mut tail, &chunk[..n], MAX_STDERR_CAPTURE_BYTES),
                }
            }
            let text = String::from_utf8_lossy(&tail);
            truncate_utf8_tail(text.trim(), MAX_STDERR_DISPLAY_BYTES)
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
        let mut seen_cursors = HashSet::new();
        let mut pages = 0usize;

        loop {
            pages += 1;
            if pages > MAX_TOOL_PAGES {
                anyhow::bail!("tools/list pagination exceeded maximum of {MAX_TOOL_PAGES} pages");
            }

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

            let next_cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);

            match next_cursor {
                None => break,
                Some(c) if c.is_empty() => break,
                Some(c) => {
                    if !seen_cursors.insert(c.clone()) {
                        anyhow::bail!("tools/list pagination cycle detected on cursor `{c}`");
                    }
                    cursor = Some(c);
                }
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

fn append_tail(tail: &mut Vec<u8>, chunk: &[u8], max_bytes: usize) {
    if max_bytes == 0 {
        tail.clear();
        return;
    }
    if chunk.len() >= max_bytes {
        tail.clear();
        tail.extend_from_slice(&chunk[chunk.len() - max_bytes..]);
        return;
    }
    let overflow = (tail.len() + chunk.len()).saturating_sub(max_bytes);
    if overflow > 0 {
        tail.drain(..overflow);
    }
    tail.extend_from_slice(chunk);
}

fn truncate_utf8_tail(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let mut start = text.len() - max_bytes;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("...{}", &text[start..])
}

fn format_spawn_error(command: &str, is_windows: bool, is_not_found: bool, err: &str) -> String {
    if is_windows && is_not_found {
        let lower = command.to_ascii_lowercase();
        if matches!(lower.as_str(), "npx" | "npm" | "pnpx" | "pnpm" | "yarn") {
            return format!(
                "failed to spawn command `{command}`: {err} (hint: on Windows use `{command}.cmd`)"
            );
        }
    }
    format!("failed to spawn command `{command}`: {err}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_tail_bounds_memory_to_max_bytes() {
        let mut tail = Vec::new();
        append_tail(&mut tail, b"abcdef", 8);
        assert_eq!(&tail, b"abcdef");
        append_tail(&mut tail, b"ghij", 8);
        assert_eq!(&tail, b"cdefghij");
        append_tail(&mut tail, b"0123456789", 8);
        assert_eq!(&tail, b"23456789");
    }

    #[test]
    fn truncate_utf8_tail_avoids_splitting_multibyte_chars() {
        let text = "abcééé";
        assert_eq!(truncate_utf8_tail(text, 20), "abcééé");
        // Slicing 5 bytes from the end lands inside the first 'é' (2 bytes each).
        let truncated = truncate_utf8_tail(text, 5);
        assert_eq!(truncated, "...éé");
    }

    #[test]
    fn format_spawn_error_adds_windows_cmd_shim_hint() {
        let msg = format_spawn_error("npx", true, true, "program not found");
        assert!(msg.contains("npx.cmd"));
        let unix_msg = format_spawn_error("npx", false, true, "program not found");
        assert!(!unix_msg.contains("npx.cmd"));
    }
}
