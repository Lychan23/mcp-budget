use crate::diff::DiffReport;
use crate::model::{BudgetReport, BudgetStatus};

pub fn print_check_report(report: &BudgetReport) {
    println!(
        "mcp-budget v{}  (tokenizer: {})",
        env!("CARGO_PKG_VERSION"),
        report.tokenizer
    );
    println!();
    println!(
        "{:<22} {:>6} {:>10} {:>10} {:>9}  {}",
        "SERVER", "TOOLS", "SCHEMA", "DESC", "TOTAL", "STATUS"
    );
    println!("{}", "-".repeat(72));

    for server in &report.servers {
        let status_label = match (&server.status, server.budget_limit) {
            (BudgetStatus::Error, _) => "ERROR".to_string(),
            (BudgetStatus::Fail, Some(limit)) => format!("FAIL (> {})", format_num(limit)),
            (BudgetStatus::Warn, Some(limit)) => format!("WARN (cap {})", format_num(limit)),
            (BudgetStatus::Ok, _) => "OK".to_string(),
            (other, None) => format!("{other:?}").to_uppercase(),
        };

        println!(
            "{:<22} {:>6} {:>10} {:>10} {:>9}  {}",
            truncate(&server.name, 22),
            server.tool_count,
            format_num(server.schema_tokens),
            format_num(server.description_tokens),
            format_num(server.total_tokens),
            status_label
        );

        if let Some(err) = &server.error {
            println!("  -> {err}");
        }
    }

    println!("{}", "-".repeat(72));
    let total_tools: usize = report.servers.iter().map(|s| s.tool_count).sum();
    let total_schema: usize = report.servers.iter().map(|s| s.schema_tokens).sum();
    let total_desc: usize = report.servers.iter().map(|s| s.description_tokens).sum();
    let total_status = match (report.total_status, report.max_total) {
        (BudgetStatus::Fail, Some(limit)) => format!("FAIL (limit: {})", format_num(limit)),
        (BudgetStatus::Warn, Some(limit)) => format!("WARN (limit: {})", format_num(limit)),
        (_, Some(limit)) => format!("OK (limit: {})", format_num(limit)),
        (_, None) => "OK".to_string(),
    };
    println!(
        "{:<22} {:>6} {:>10} {:>10} {:>9}  {}",
        "TOTAL",
        total_tools,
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
        all_tools.sort_by(|a, b| b.2.cmp(&a.2));

        if !all_tools.is_empty() {
            println!();
            println!("Top {} heaviest tools:", report.top_tools_limit.min(all_tools.len()));
            for (idx, (server, tool, tokens)) in all_tools
                .into_iter()
                .take(report.top_tools_limit)
                .enumerate()
            {
                println!(
                    "  {}. {}::{}  {} tokens",
                    idx + 1,
                    server,
                    tool,
                    format_num(tokens)
                );
            }
        }
    }
}

pub fn print_diff_report(diff: &DiffReport) {
    let sign = if diff.total_delta > 0 { "+" } else { "" };
    println!(
        "mcp-budget diff  (tokenizer: {})",
        diff.tokenizer
    );
    println!(
        "Total: {} -> {} ({}{})",
        format_num(diff.before_total),
        format_num(diff.after_total),
        sign,
        diff.total_delta
    );

    if !diff.added_tools.is_empty() {
        println!();
        println!("Added tools ({}):", diff.added_tools.len());
        for t in &diff.added_tools {
            println!("  + {}::{}  +{} tokens", t.server, t.tool, t.after_tokens);
        }
    }

    if !diff.removed_tools.is_empty() {
        println!();
        println!("Removed tools ({}):", diff.removed_tools.len());
        for t in &diff.removed_tools {
            println!("  - {}::{}  -{} tokens", t.server, t.tool, t.before_tokens);
        }
    }

    if !diff.changed_tools.is_empty() {
        println!();
        println!("Changed tools ({}):", diff.changed_tools.len());
        for t in &diff.changed_tools {
            let s = if t.delta > 0 { "+" } else { "" };
            println!(
                "  ~ {}::{}  {} -> {} ({}{})",
                t.server, t.tool, t.before_tokens, t.after_tokens, s, t.delta
            );
        }
    }

    if diff.added_tools.is_empty() && diff.removed_tools.is_empty() && diff.changed_tools.is_empty()
    {
        println!("No schema token changes detected.");
    }
}

fn format_num(n: usize) -> String {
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
