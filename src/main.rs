use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

mod cli;
mod config;
mod diff;
mod model;
mod output;
mod redact;
mod token;
mod transport;

use cli::{CheckArgs, Cli, Command, DiffArgs, InspectArgs, OutputFormat, SnapshotArgs};
use model::{BudgetPolicy, BudgetReport, BudgetStatus, ServerReport, ServerSpec, Snapshot};
use token::{measure_tools, Tokenizer};
use transport::stdio::StdioClient;
use transport::McpClient;

const EXIT_OK: u8 = 0;
const EXIT_POLICY_FAIL: u8 = 1;
const EXIT_RUNTIME_ERROR: u8 = 2;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Command::Check(args) => run_check(args).await,
        Command::Inspect(args) => run_inspect(args).await,
        Command::Snapshot(args) => run_snapshot(args).await,
        Command::Diff(args) => run_diff(args).await,
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(EXIT_RUNTIME_ERROR)
        }
    }
}

async fn run_check(args: CheckArgs) -> Result<u8> {
    let config_path = config::discover_mcp_config(args.config.as_deref())?;
    let servers = config::mcp_json::load_servers(&config_path)?;
    let policy = config::load_budget_policy(args.budget_file.as_deref())?;

    let tokenizer_name = args
        .tokenizer
        .or_else(|| policy.tokenizer.clone())
        .unwrap_or_else(|| "cl100k_base".to_string());
    let tokenizer = Arc::new(Tokenizer::from_name(&tokenizer_name)?);

    let timeout = Duration::from_secs(args.timeout);
    let selected = filter_servers(servers, &args.server, &policy);
    let mut reports =
        scan_servers_concurrent(selected, tokenizer.clone(), timeout, args.concurrency).await;
    let mut had_error = false;

    for report in &mut reports {
        if report.error.is_some() {
            had_error = true;
        }
        evaluate_server_budget(report, args.max_per_server, &policy);
    }

    let total_tokens: usize = reports.iter().map(|r| r.total_tokens).sum();
    let max_total = args.max_total.or(policy.max_total);
    let total_exceeded = max_total.is_some_and(|limit| total_tokens > limit);
    let server_exceeded = reports.iter().any(|r| r.status == BudgetStatus::Fail);

    let budget_report = BudgetReport {
        tokenizer: tokenizer.name().to_string(),
        total_tokens,
        max_total,
        total_status: compute_total_status(
            had_error,
            args.allow_errors,
            total_tokens,
            max_total,
            policy.warn_ratio.unwrap_or(0.85),
        ),
        servers: reports,
        top_tools_limit: args.top,
    };

    match args.format {
        OutputFormat::Table => output::table::print_check_report(&budget_report),
        OutputFormat::Json => output::json::print_pretty(&budget_report)?,
        OutputFormat::Markdown => output::markdown::print_check_report(&budget_report),
    }

    if had_error && !args.allow_errors {
        return Ok(EXIT_RUNTIME_ERROR);
    }
    if total_exceeded || server_exceeded {
        return Ok(EXIT_POLICY_FAIL);
    }
    Ok(EXIT_OK)
}

async fn run_inspect(args: InspectArgs) -> Result<u8> {
    if args.command.is_empty() {
        anyhow::bail!("missing command after `--` (HTTP --url support arrives in v0.2.0)");
    }

    let tokenizer = Tokenizer::from_name(&args.tokenizer)?;
    let timeout = Duration::from_secs(args.timeout);
    let (cmd, rest) = args.command.split_first().context("empty server command")?;

    let spec = ServerSpec::Stdio {
        command: cmd.clone(),
        args: rest.to_vec(),
        env: BTreeMap::new(),
    };

    let report = scan_server(cmd, &spec, &tokenizer, timeout).await;
    let had_error = report.error.is_some();

    let budget_report = BudgetReport {
        tokenizer: tokenizer.name().to_string(),
        total_tokens: report.total_tokens,
        max_total: None,
        total_status: if had_error {
            BudgetStatus::Error
        } else {
            BudgetStatus::Ok
        },
        servers: vec![report],
        top_tools_limit: args.top,
    };

    match args.format {
        OutputFormat::Table => output::table::print_check_report(&budget_report),
        OutputFormat::Json => output::json::print_pretty(&budget_report)?,
        OutputFormat::Markdown => output::markdown::print_check_report(&budget_report),
    }

    if had_error {
        Ok(EXIT_RUNTIME_ERROR)
    } else {
        Ok(EXIT_OK)
    }
}

async fn run_snapshot(args: SnapshotArgs) -> Result<u8> {
    let config_path = config::discover_mcp_config(args.config.as_deref())?;
    let servers = config::mcp_json::load_servers(&config_path)?;
    let policy = config::load_budget_policy(args.budget_file.as_deref())?;
    let tokenizer = Arc::new(Tokenizer::from_name(&args.tokenizer)?);
    let timeout = Duration::from_secs(args.timeout);

    let selected = filter_servers(servers, &args.server, &policy);
    let scanned =
        scan_servers_concurrent(selected, tokenizer.clone(), timeout, args.concurrency).await;

    let mut reports = Vec::with_capacity(scanned.len());
    for report in scanned {
        if let Some(err) = &report.error {
            if args.allow_errors {
                eprintln!("warning: skipping server `{}`: {err}", report.name);
                continue;
            }
            anyhow::bail!("failed to snapshot server `{}`: {err}", report.name);
        }
        reports.push(report);
    }

    let snapshot = Snapshot::from_reports(tokenizer.name(), &reports);
    let json = serde_json::to_string_pretty(&snapshot)?;
    fs::write(&args.out, format!("{json}\n"))
        .with_context(|| format!("failed to write snapshot to {}", args.out.display()))?;

    println!(
        "Wrote snapshot ({} tokens across {} server(s)) to {}",
        snapshot.total_tokens,
        snapshot.servers.len(),
        args.out.display()
    );
    Ok(EXIT_OK)
}

async fn run_diff(args: DiffArgs) -> Result<u8> {
    let baseline = load_snapshot(&args.baseline)?;
    if baseline.schema_version < model::SNAPSHOT_SCHEMA_VERSION {
        eprintln!(
            "warning: baseline snapshot uses schemaVersion {} (no contentHash); run `mcp-budget snapshot` to upgrade to v{}",
            baseline.schema_version,
            model::SNAPSHOT_SCHEMA_VERSION
        );
    }
    let config_path = config::discover_mcp_config(args.config.as_deref())?;
    let servers = config::mcp_json::load_servers(&config_path)?;
    let policy = config::load_budget_policy(args.budget_file.as_deref())?;
    let tokenizer = Arc::new(Tokenizer::from_name(&baseline.tokenizer)?);
    let timeout = Duration::from_secs(args.timeout);

    let selected = filter_servers(servers, &args.server, &policy);
    let scanned =
        scan_servers_concurrent(selected, tokenizer.clone(), timeout, args.concurrency).await;

    let mut reports = Vec::with_capacity(scanned.len());
    for report in scanned {
        if let Some(err) = &report.error {
            if args.allow_errors {
                eprintln!("warning: skipping server `{}`: {err}", report.name);
                continue;
            }
            anyhow::bail!("failed to scan server `{}`: {err}", report.name);
        }
        reports.push(report);
    }

    let current = Snapshot::from_reports(tokenizer.name(), &reports);
    let result = diff::compare_snapshots(&baseline, &current);

    match args.format {
        OutputFormat::Table => output::table::print_diff_report(&result),
        OutputFormat::Json => output::json::print_pretty(&result)?,
        OutputFormat::Markdown => output::markdown::print_diff_report(&result),
    }

    let delta_failed = args
        .max_delta
        .is_some_and(|limit| result.total_delta > limit);
    let added_failed = args.fail_on_added && !result.added_tools.is_empty();
    let removed_failed = args.fail_on_removed && !result.removed_tools.is_empty();
    let modified_failed = args.fail_on_modified && !result.changed_tools.is_empty();

    if delta_failed || added_failed || removed_failed || modified_failed {
        Ok(EXIT_POLICY_FAIL)
    } else {
        Ok(EXIT_OK)
    }
}

async fn scan_servers_concurrent(
    servers: BTreeMap<String, ServerSpec>,
    tokenizer: Arc<Tokenizer>,
    timeout: Duration,
    concurrency: usize,
) -> Vec<ServerReport> {
    let limit = concurrency.max(1);
    let semaphore = Arc::new(Semaphore::new(limit));
    let mut join_set = JoinSet::new();

    for (name, spec) in servers {
        let permit_sem = semaphore.clone();
        let tok = tokenizer.clone();
        join_set.spawn(async move {
            let _permit = permit_sem
                .acquire_owned()
                .await
                .expect("semaphore closed unexpectedly");
            scan_server(&name, &spec, &tok, timeout).await
        });
    }

    let mut reports = Vec::new();
    while let Some(res) = join_set.join_next().await {
        match res {
            Ok(report) => reports.push(report),
            Err(err) => {
                reports.push(ServerReport::with_error(
                    "<internal>",
                    format!("scan task failed: {err}"),
                ));
            }
        }
    }

    reports.sort_by(|a, b| a.name.cmp(&b.name));
    reports
}

async fn scan_server(
    name: &str,
    spec: &ServerSpec,
    tokenizer: &Tokenizer,
    timeout: Duration,
) -> ServerReport {
    match spec {
        ServerSpec::Stdio { command, args, env } => {
            let client_res = StdioClient::connect(command, args, env, timeout).await;
            let mut client = match client_res {
                Ok(c) => c,
                Err(err) => {
                    return ServerReport::with_error(
                        name,
                        redact::scrub_secrets(&format!("{err:#}"), env),
                    );
                }
            };

            let tools_res = client.list_tools(timeout).await;
            let _ = client.close().await;

            match tools_res {
                Ok(tools) => {
                    let measured = measure_tools(&tools, tokenizer);
                    ServerReport::from_tools(name, measured)
                }
                Err(err) => {
                    ServerReport::with_error(name, redact::scrub_secrets(&format!("{err:#}"), env))
                }
            }
        }
        ServerSpec::Http { .. } => ServerReport::with_error(
            name,
            "HTTP/SSE transport is planned for v0.2.0 (currently stdio only)".to_string(),
        ),
    }
}

fn filter_servers(
    servers: BTreeMap<String, ServerSpec>,
    only: &[String],
    policy: &BudgetPolicy,
) -> BTreeMap<String, ServerSpec> {
    servers
        .into_iter()
        .filter(|(name, _)| {
            if !only.is_empty() {
                return only.iter().any(|item| item == name);
            }
            !policy.ignore.iter().any(|ignored| ignored == name)
        })
        .collect()
}

fn compute_total_status(
    had_error: bool,
    allow_errors: bool,
    total_tokens: usize,
    max_total: Option<usize>,
    warn_ratio: f64,
) -> BudgetStatus {
    if had_error && !allow_errors {
        return BudgetStatus::Error;
    }
    match max_total {
        Some(limit) if total_tokens > limit => BudgetStatus::Fail,
        Some(limit) if (total_tokens as f64) >= (limit as f64) * warn_ratio => BudgetStatus::Warn,
        _ => BudgetStatus::Ok,
    }
}

fn evaluate_server_budget(
    report: &mut ServerReport,
    cli_max_per_server: Option<usize>,
    policy: &BudgetPolicy,
) {
    if report.error.is_some() {
        report.status = BudgetStatus::Error;
        return;
    }

    let server_limit = policy
        .servers
        .get(&report.name)
        .map(|rule| rule.max_tokens)
        .or(cli_max_per_server)
        .or(policy.max_per_server);

    report.budget_limit = server_limit;
    let warn_ratio = policy.warn_ratio.unwrap_or(0.85);

    report.status = match server_limit {
        Some(limit) if report.total_tokens > limit => BudgetStatus::Fail,
        Some(limit) if (report.total_tokens as f64) >= (limit as f64) * warn_ratio => {
            BudgetStatus::Warn
        }
        _ => BudgetStatus::Ok,
    };
}

fn load_snapshot(path: &Path) -> Result<Snapshot> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read baseline snapshot {}", path.display()))?;
    serde_json::from_str(&raw)
        .with_context(|| format!("invalid snapshot JSON in {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ServerBudgetRule, ToolCost};

    fn dummy_spec() -> ServerSpec {
        ServerSpec::Stdio {
            command: "echo".to_string(),
            args: Vec::new(),
            env: BTreeMap::new(),
        }
    }

    #[test]
    fn filter_servers_respects_policy_ignore_and_cli_only() {
        let mut servers = BTreeMap::new();
        servers.insert("a".to_string(), dummy_spec());
        servers.insert("b".to_string(), dummy_spec());
        servers.insert("c".to_string(), dummy_spec());

        let policy = BudgetPolicy {
            ignore: vec!["b".to_string()],
            ..BudgetPolicy::default()
        };

        let ignored = filter_servers(servers.clone(), &[], &policy);
        assert!(ignored.contains_key("a"));
        assert!(!ignored.contains_key("b"));
        assert!(ignored.contains_key("c"));

        let only = filter_servers(servers, &["b".to_string()], &policy);
        assert_eq!(only.len(), 1);
        assert!(only.contains_key("b"));
    }

    #[test]
    fn evaluate_server_budget_applies_precedence() {
        let mut servers = BTreeMap::new();
        servers.insert("special".to_string(), ServerBudgetRule { max_tokens: 100 });
        let policy = BudgetPolicy {
            max_per_server: Some(50),
            warn_ratio: Some(0.8),
            servers,
            ..BudgetPolicy::default()
        };

        let mut report = ServerReport::from_tools(
            "special",
            vec![ToolCost {
                name: "t".to_string(),
                total_tokens: 85,
                name_tokens: 5,
                description_tokens: 30,
                schema_tokens: 50,
                content_hash: None,
            }],
        );
        evaluate_server_budget(&mut report, Some(60), &policy);
        assert_eq!(report.budget_limit, Some(100));
        assert_eq!(report.status, BudgetStatus::Warn);
    }

    #[test]
    fn compute_total_status_prioritizes_errors_unless_allowed() {
        assert_eq!(
            compute_total_status(true, false, 10, Some(100), 0.85),
            BudgetStatus::Error
        );
        assert_eq!(
            compute_total_status(true, true, 120, Some(100), 0.85),
            BudgetStatus::Fail
        );
        assert_eq!(
            compute_total_status(false, false, 85, Some(100), 0.85),
            BudgetStatus::Warn
        );
    }
}
