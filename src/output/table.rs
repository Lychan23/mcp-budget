use std::fmt::Write as _;

use crate::diff::DiffReport;
use crate::model::{BudgetReport, BudgetStatus};

pub fn print_check_report(report: &BudgetReport) {
    print!("{}", format_check_report(report));
}

pub fn format_check_report(report: &BudgetReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "mcp-budget v{}  (tokenizer: {})",
        env!("CARGO_PKG_VERSION"),
        report.tokenizer
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{:<22} {:>6} {:>7} {:>10} {:>10} {:>9}  STATUS",
        "SERVER", "TOOLS", "NAME", "SCHEMA", "DESC", "TOTAL"
    );
    let _ = writeln!(out, "{}", "-".repeat(80));

    for server in &report.servers {
        let status_label = match (&server.status, server.budget_limit) {
            (BudgetStatus::Error, _) => "ERROR".to_string(),
            (BudgetStatus::Fail, Some(limit)) => format!("FAIL (> {})", format_num(limit)),
            (BudgetStatus::Warn, Some(limit)) => format!("WARN (cap {})", format_num(limit)),
            (BudgetStatus::Ok, _) => "OK".to_string(),
            (other, None) => format!("{other:?}").to_uppercase(),
        };

        let _ = writeln!(
            out,
            "{:<22} {:>6} {:>7} {:>10} {:>10} {:>9}  {}",
            truncate(&server.name, 22),
            server.tool_count,
            format_num(server.name_tokens),
            format_num(server.schema_tokens),
            format_num(server.description_tokens),
            format_num(server.total_tokens),
            status_label
        );

        if let Some(err) = &server.error {
            let _ = writeln!(out, "  -> {err}");
        }
    }

    let _ = writeln!(out, "{}", "-".repeat(80));
    let total_tools: usize = report.servers.iter().map(|s| s.tool_count).sum();
    let total_name: usize = report.servers.iter().map(|s| s.name_tokens).sum();
    let total_schema: usize = report.servers.iter().map(|s| s.schema_tokens).sum();
    let total_desc: usize = report.servers.iter().map(|s| s.description_tokens).sum();
    let total_status = match (report.total_status, report.max_total) {
        (BudgetStatus::Error, Some(limit)) => format!("ERROR (limit: {})", format_num(limit)),
        (BudgetStatus::Error, None) => "ERROR".to_string(),
        (BudgetStatus::Fail, Some(limit)) => format!("FAIL (limit: {})", format_num(limit)),
        (BudgetStatus::Warn, Some(limit)) => format!("WARN (limit: {})", format_num(limit)),
        (_, Some(limit)) => format!("OK (limit: {})", format_num(limit)),
        (_, None) => "OK".to_string(),
    };
    let _ = writeln!(
        out,
        "{:<22} {:>6} {:>7} {:>10} {:>10} {:>9}  {}",
        "TOTAL",
        total_tools,
        format_num(total_name),
        format_num(total_schema),
        format_num(total_desc),
        format_num(report.total_tokens),
        total_status
    );

    if report.top_tools_limit > 0 {
        let mut all_tools: Vec<(&str, &str, usize)> = Vec::new();
        for server in &report.servers {
            for tool in &server.tools {
                all_tools.push((&server.name, &tool.name, tool.total_tokens));
            }
        }
        all_tools.sort_by_key(|a| (std::cmp::Reverse(a.2), a.0, a.1));

        if !all_tools.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "Top {} heaviest tools:",
                report.top_tools_limit.min(all_tools.len())
            );
            for (idx, (server, tool, tokens)) in all_tools
                .into_iter()
                .take(report.top_tools_limit)
                .enumerate()
            {
                let _ = writeln!(
                    out,
                    "  {}. {}::{}  {} tokens",
                    idx + 1,
                    server,
                    tool,
                    format_num(tokens)
                );
            }
        }
    }

    out
}

pub fn print_diff_report(diff: &DiffReport) {
    print!("{}", format_diff_report(diff));
}

pub fn format_diff_report(diff: &DiffReport) -> String {
    let mut out = String::new();
    let sign = if diff.total_delta > 0 { "+" } else { "" };
    let _ = writeln!(out, "mcp-budget diff  (tokenizer: {})", diff.tokenizer);
    let _ = writeln!(
        out,
        "Total: {} -> {} ({}{})",
        format_num(diff.before_total),
        format_num(diff.after_total),
        sign,
        diff.total_delta
    );

    if !diff.server_deltas.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Server deltas ({}):", diff.server_deltas.len());
        for s in &diff.server_deltas {
            let dsign = if s.delta > 0 { "+" } else { "" };
            let _ = writeln!(
                out,
                "  {}  {} -> {} ({}{})  tools: {} -> {}",
                s.server,
                format_num(s.before_tokens),
                format_num(s.after_tokens),
                dsign,
                s.delta,
                s.before_tool_count,
                s.after_tool_count
            );
        }
    }

    if !diff.added_tools.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Added tools ({}):", diff.added_tools.len());
        for t in &diff.added_tools {
            let _ = writeln!(
                out,
                "  + {}::{}  +{} tokens",
                t.server, t.tool, t.after_tokens
            );
        }
    }

    if !diff.removed_tools.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Removed tools ({}):", diff.removed_tools.len());
        for t in &diff.removed_tools {
            let _ = writeln!(
                out,
                "  - {}::{}  -{} tokens",
                t.server, t.tool, t.before_tokens
            );
        }
    }

    if !diff.changed_tools.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Changed tools ({}):", diff.changed_tools.len());
        for t in &diff.changed_tools {
            let s = if t.delta > 0 { "+" } else { "" };
            let note = if t.delta == 0 && t.content_changed {
                " [content changed]"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "  ~ {}::{}  {} -> {} ({}{}){}",
                t.server, t.tool, t.before_tokens, t.after_tokens, s, t.delta, note
            );
        }
    }

    if diff.added_tools.is_empty() && diff.removed_tools.is_empty() && diff.changed_tools.is_empty()
    {
        let _ = writeln!(out, "No schema or content changes detected.");
    }

    out
}

pub(crate) fn format_num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_len.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ServerReport, ToolCost};

    #[test]
    fn total_row_shows_error_when_total_status_is_error() {
        let report = BudgetReport {
            tokenizer: "cl100k_base".to_string(),
            total_tokens: 0,
            max_total: None,
            total_status: BudgetStatus::Error,
            servers: vec![ServerReport::with_error("bad", "boom".to_string())],
            top_tools_limit: 5,
        };
        let rendered = format_check_report(&report);
        assert!(rendered.contains("TOTAL"));
        assert!(rendered.contains("ERROR"));
        assert!(!rendered.lines().last().unwrap().ends_with("OK"));
    }

    #[test]
    fn check_report_includes_name_column() {
        let report = BudgetReport {
            tokenizer: "approx".to_string(),
            total_tokens: 15,
            max_total: Some(100),
            total_status: BudgetStatus::Ok,
            servers: vec![ServerReport::from_tools(
                "demo",
                vec![ToolCost {
                    name: "ping".to_string(),
                    total_tokens: 15,
                    name_tokens: 2,
                    description_tokens: 5,
                    schema_tokens: 8,
                    content_hash: None,
                }],
            )],
            top_tools_limit: 1,
        };
        let rendered = format_check_report(&report);
        assert!(rendered.contains("NAME"));
        assert!(rendered.contains("demo"));
        assert!(rendered.contains("2"));
        assert!(rendered.contains("OK (limit: 100)"));
    }

    #[test]
    fn top_tools_breaks_ties_deterministically_by_server_then_tool() {
        let report = BudgetReport {
            tokenizer: "approx".to_string(),
            total_tokens: 30,
            max_total: None,
            total_status: BudgetStatus::Ok,
            servers: vec![
                ServerReport::from_tools(
                    "zeta",
                    vec![ToolCost {
                        name: "a_tool".to_string(),
                        total_tokens: 15,
                        name_tokens: 1,
                        description_tokens: 4,
                        schema_tokens: 10,
                        content_hash: None,
                    }],
                ),
                ServerReport::from_tools(
                    "alpha",
                    vec![ToolCost {
                        name: "z_tool".to_string(),
                        total_tokens: 15,
                        name_tokens: 1,
                        description_tokens: 4,
                        schema_tokens: 10,
                        content_hash: None,
                    }],
                ),
            ],
            top_tools_limit: 2,
        };
        let rendered = format_check_report(&report);
        let alpha_pos = rendered.find("alpha::z_tool").unwrap();
        let zeta_pos = rendered.find("zeta::a_tool").unwrap();
        assert!(alpha_pos < zeta_pos);
    }

    #[test]
    fn diff_report_shows_server_deltas_and_content_changed() {
        use crate::diff::{DiffReport, ServerDelta, ToolDelta};

        let diff = DiffReport {
            tokenizer: "cl100k_base".to_string(),
            before_total: 100,
            after_total: 100,
            total_delta: 0,
            server_deltas: vec![ServerDelta {
                server: "github".to_string(),
                before_tokens: 90,
                after_tokens: 100,
                delta: 10,
                before_tool_count: 2,
                after_tool_count: 2,
            }],
            added_tools: Vec::new(),
            removed_tools: Vec::new(),
            changed_tools: vec![ToolDelta {
                server: "github".to_string(),
                tool: "search".to_string(),
                before_tokens: 50,
                after_tokens: 50,
                delta: 0,
                content_changed: true,
            }],
        };
        let rendered = format_diff_report(&diff);
        assert!(rendered.contains("Server deltas (1):"));
        assert!(rendered.contains("[content changed]"));
    }
}
