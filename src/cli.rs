use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "mcp-budget",
    version,
    about = "Measure the context-window token cost of your MCP servers and fail CI on schema bloat."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Scan all servers in an MCP config and evaluate token budgets.
    Check(CheckArgs),
    /// Inspect a single stdio MCP server ad-hoc without a config file.
    Inspect(InspectArgs),
    /// Save a canonical baseline snapshot (.mcp-budget.lock.json).
    Snapshot(SnapshotArgs),
    /// Diff live MCP tool schemas against a saved baseline snapshot.
    Diff(DiffArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Markdown,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Path to mcp.json (auto-discovers .mcp.json, mcp.json, .cursor/mcp.json, or .vscode/mcp.json).
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Path to .mcp-budget.json policy file.
    #[arg(long)]
    pub budget_file: Option<PathBuf>,

    /// Fail if total tokens across all servers exceed this number.
    #[arg(long)]
    pub max_total: Option<usize>,

    /// Default token cap for any individual server.
    #[arg(long)]
    pub max_per_server: Option<usize>,

    /// Tokenizer: cl100k_base (default), o200k_base, or approx.
    #[arg(long)]
    pub tokenizer: Option<String>,

    /// Number of heaviest tools to show in table/markdown output.
    #[arg(long, default_value_t = 5)]
    pub top: usize,

    /// Per-server connect + tools/list timeout in seconds.
    #[arg(long, default_value_t = 15)]
    pub timeout: u64,

    /// Maximum number of servers to scan concurrently.
    #[arg(long, default_value_t = 4)]
    pub concurrency: usize,

    /// Restrict check to specific server name(s). Can be repeated.
    #[arg(long)]
    pub server: Vec<String>,

    /// Output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    pub format: OutputFormat,

    /// Continue and only fail on budget violations if a server fails to connect.
    #[arg(long)]
    pub allow_errors: bool,
}

#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Tokenizer: cl100k_base (default), o200k_base, or approx.
    #[arg(long, default_value = "cl100k_base")]
    pub tokenizer: String,

    /// Number of heaviest tools to show.
    #[arg(long, default_value_t = 5)]
    pub top: usize,

    /// Connect + tools/list timeout in seconds.
    #[arg(long, default_value_t = 15)]
    pub timeout: u64,

    /// Output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    pub format: OutputFormat,

    /// Command and arguments to launch the stdio MCP server (after `--`).
    #[arg(last = true, required = true)]
    pub command: Vec<String>,
}

#[derive(Debug, Args)]
pub struct SnapshotArgs {
    /// Path to mcp.json.
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Path to .mcp-budget.json policy file.
    #[arg(long)]
    pub budget_file: Option<PathBuf>,

    /// Output baseline snapshot file.
    #[arg(long, default_value = ".mcp-budget.lock.json")]
    pub out: PathBuf,

    /// Tokenizer: cl100k_base (default), o200k_base, or approx.
    #[arg(long, default_value = "cl100k_base")]
    pub tokenizer: String,

    /// Per-server connect + tools/list timeout in seconds.
    #[arg(long, default_value_t = 15)]
    pub timeout: u64,

    /// Maximum number of servers to scan concurrently.
    #[arg(long, default_value_t = 4)]
    pub concurrency: usize,

    /// Restrict snapshot to specific server name(s). Can be repeated.
    #[arg(long)]
    pub server: Vec<String>,

    /// Skip servers that fail to connect instead of aborting the snapshot.
    #[arg(long)]
    pub allow_errors: bool,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// Path to baseline snapshot JSON.
    #[arg(long, default_value = ".mcp-budget.lock.json")]
    pub baseline: PathBuf,

    /// Path to mcp.json.
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Path to .mcp-budget.json policy file.
    #[arg(long)]
    pub budget_file: Option<PathBuf>,

    /// Fail if total token growth exceeds this delta.
    #[arg(long)]
    pub max_delta: Option<isize>,

    /// Fail if any new tool was added.
    #[arg(long)]
    pub fail_on_added: bool,

    /// Fail if any existing tool was removed.
    #[arg(long)]
    pub fail_on_removed: bool,

    /// Fail if any existing tool changed tokens or content hash.
    #[arg(long)]
    pub fail_on_modified: bool,

    /// Per-server connect + tools/list timeout in seconds.
    #[arg(long, default_value_t = 15)]
    pub timeout: u64,

    /// Maximum number of servers to scan concurrently.
    #[arg(long, default_value_t = 4)]
    pub concurrency: usize,

    /// Restrict diff to specific server name(s). Can be repeated.
    #[arg(long)]
    pub server: Vec<String>,

    /// Output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    pub format: OutputFormat,

    /// Skip servers that fail to connect instead of aborting the diff.
    #[arg(long)]
    pub allow_errors: bool,
}
