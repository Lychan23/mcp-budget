use std::fmt::Write as _;

use crate::diff::DiffReport;
use crate::model::{BudgetReport, BudgetStatus};
use crate::output::table::format_num;

pub fn print_check_report(report: &BudgetReport) {
    print!("{}", format_check_report(report));
}

pub fn format_check_report(report: &BudgetReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### mcp-budget v{} (`{}`)",
        env!("CARGO_PKG_VERSION"),
        report.tokenizer
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Server | Tools | Name | Schema | Desc | Total | Status |"
    );
    let _ = writeln!(out, "| --- | ---: | ---: | ---: | ---: | ---: | --- |");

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
            "| `{}` | {} | {} | {} | {} | {} | {} |",
            escape_md(&server.name),
            server.tool_count,
            format_num(server.name_tokens),
            format_num(server.schema_tokens),
            format_num(server.description_tokens),
            format_num(server.total_tokens),
            status_label
        );
    }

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
        "| **TOTAL** | **{}** | **{}** | **{}** | **{}** | **{}** | **{}** |",
        total_tools,
        format_num(total_name),
        format_num(total_schema),
        format_num(total_desc),
        format_num(report.total_tokens),
        total_status
    );

    let errors: Vec<(&str, &str)> = report
        .servers
        .iter()
        .filter_map(|s| s.error.as_deref().map(|err| (s.name.as_str(), err)))
        .collect();
    if !errors.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "#### Errors");
        for (server, err) in errors {
            let _ = writeln!(out, "- `{}`: {}", escape_md(server), err);
        }
    }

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
                "#### Top {} heaviest tools",
                report.top_tools_limit.min(all_tools.len())
            );
            for (idx, (server, tool, tokens)) in all_tools
                .into_iter()
                .take(report.top_tools_limit)
                .enumerate()
            {
                let _ = writeln!(
                    out,
                    "{}. `{}::{}` — {} tokens",
                    idx + 1,
                    escape_md(server),
                    escape_md(tool),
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
    let _ = writeln!(out, "### mcp-budget diff (`{}`)", diff.tokenizer);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "**Total:** {} → {} (`{}{}`)",
        format_num(diff.before_total),
        format_num(diff.after_total),
        sign,
        diff.total_delta
    );

    if !diff.server_deltas.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "| Server | Before | After | Delta | Tools |");
        let _ = writeln!(out, "| --- | ---: | ---: | ---: | ---: |");
        for s in &diff.server_deltas {
            let dsign = if s.delta > 0 { "+" } else { "" };
            let _ = writeln!(
                out,
                "| `{}` | {} | {} | `{}{}` | {} → {} |",
                escape_md(&s.server),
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
        let _ = writeln!(out, "#### Added tools ({})", diff.added_tools.len());
        for t in &diff.added_tools {
            let _ = writeln!(
                out,
                "- `+` `{}::{}` (`+{}` tokens)",
                escape_md(&t.server),
                escape_md(&t.tool),
                t.after_tokens
            );
        }
    }

    if !diff.removed_tools.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "#### Removed tools ({})", diff.removed_tools.len());
        for t in &diff.removed_tools {
            let _ = writeln!(
                out,
                "- `-` `{}::{}` (`-{}` tokens)",
                escape_md(&t.server),
                escape_md(&t.tool),
                t.before_tokens
            );
        }
    }

    if !diff.changed_tools.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "#### Changed tools ({})", diff.changed_tools.len());
        for t in &diff.changed_tools {
            let s = if t.delta > 0 { "+" } else { "" };
            let note = if t.delta == 0 && t.content_changed {
                " — content changed"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "- `~` `{}::{}` ({} → {}, `{}{}`{})",
                escape_md(&t.server),
                escape_md(&t.tool),
                t.before_tokens,
                t.after_tokens,
                s,
                t.delta,
                note
            );
        }
    }

    if diff.added_tools.is_empty() && diff.removed_tools.is_empty() && diff.changed_tools.is_empty()
    {
        let _ = writeln!(out);
        let _ = writeln!(out, "No schema or content changes detected.");
    }

    out
}

fn escape_md(s: &str) -> String {
    s.replace('|', "\\|").replace('`', "\\`")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{ServerDelta, ToolDelta};
    use crate::model::{ServerReport, ToolCost};

    #[test]
    fn renders_markdown_check_table_with_name_column() {
        let report = BudgetReport {
            tokenizer: "cl100k_base".to_string(),
            total_tokens: 100,
            max_total: Some(500),
            total_status: BudgetStatus::Ok,
            servers: vec![ServerReport::from_tools(
                "github",
                vec![ToolCost {
                    name: "list_prs".to_string(),
                    total_tokens: 100,
                    name_tokens: 3,
                    description_tokens: 27,
                    schema_tokens: 70,
                    content_hash: None,
                }],
            )],
            top_tools_limit: 1,
        };
        let md = format_check_report(&report);
        assert!(md.contains("| Server | Tools | Name | Schema | Desc | Total | Status |"));
        assert!(md.contains("| `github` | 1 | 3 | 70 | 27 | 100 | OK |"));
        assert!(md.contains("#### Top 1 heaviest tools"));
    }

    #[test]
    fn renders_markdown_diff_with_server_deltas_and_content_changed() {
        let diff = DiffReport {
            tokenizer: "cl100k_base".to_string(),
            before_total: 100,
            after_total: 120,
            total_delta: 20,
            server_deltas: vec![ServerDelta {
                server: "github".to_string(),
                before_tokens: 100,
                after_tokens: 120,
                delta: 20,
                before_tool_count: 1,
                after_tool_count: 1,
            }],
            added_tools: Vec::new(),
            removed_tools: Vec::new(),
            changed_tools: vec![ToolDelta {
                server: "github".to_string(),
                tool: "search".to_string(),
                before_tokens: 100,
                after_tokens: 100,
                delta: 0,
                content_changed: true,
            }],
        };
        let md = format_diff_report(&diff);
        assert!(md.contains("| `github` | 100 | 120 | `+20` | 1 → 1 |"));
        assert!(md.contains("content changed"));
    }

    #[test]
    fn renders_markdown_error_section_when_server_fails() {
        let report = BudgetReport {
            tokenizer: "approx".to_string(),
            total_tokens: 0,
            max_total: None,
            total_status: BudgetStatus::Error,
            servers: vec![ServerReport::with_error("bad", "spawn failed".to_string())],
            top_tools_limit: 0,
        };
        let md = format_check_report(&report);
        assert!(md.contains("**ERROR**"));
        assert!(md.contains("#### Errors"));
        assert!(md.contains("spawn failed"));
    }
}
