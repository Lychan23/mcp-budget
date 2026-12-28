use std::time::Duration;

use anyhow::Result;

use crate::model::RawTool;

pub mod stdio;

pub trait McpClient {
    async fn list_tools(&mut self, timeout: Duration) -> Result<Vec<RawTool>>;
    async fn close(&mut self) -> Result<()>;
}
