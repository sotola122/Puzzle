//! The report in textlint's `stylish` format.

use std::fmt::Write as _;

use puzzle_diag::Severity;
use unicode_width::UnicodeWidthStr;

use crate::report::LintReport;

const RESET: &str = "\x1b[0m";

fn paint(color: bool, code: &str, text: &str) -> String {
    if color {
        format!("\x1b[{code}m{text}{RESET}")
    } else {
        text.to_string()
    }
}

/// The width of a cell: its widest line, like textlint's `stringLength`.
fn cell_width(text: &str) -> usize {
    text.lines().map(UnicodeWidthStr::width).max().unwrap_or(0)
}

fn pad(text: &str, width: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(width.saturating_sub(cell_width(text)))
    )
}

fn noun(count: usize, singular: &str) -> String {
    format!("{count} {singular}{}", if count == 1 { "" } else { "s" })
}

/// Renders the findings of every file as textlint's stylish formatter does:
/// the path, one aligned row per finding (`line:column`, a check mark when
/// fixable, `error` or `warning`, the message without its final `.`, the
/// rule), and a summary. A message with several lines (a prh note) keeps
/// them, and the rule follows its last line. Returns an empty string without
/// findings.
pub fn stylish(report: &LintReport, color: bool) -> String {
    let mut out = String::from("\n");
    let mut total = 0usize;
    let mut fixable = 0usize;
    for file in report.files.iter().filter(|f| !f.messages.is_empty()) {
        total += file.messages.len();
        out.push_str(&paint(color, "4", &puzzle_diag::slash_path(&file.path)));
        out.push('\n');

        let rows: Vec<(String, String, bool, String, &str, Severity)> = file
            .messages
            .iter()
            .map(|m| {
                let message = m.message.strip_suffix('.').unwrap_or(&m.message);
                if m.fixable {
                    fixable += 1;
                }
                (
                    m.line.to_string(),
                    m.column.to_string(),
                    m.fixable,
                    message.to_string(),
                    m.rule.as_str(),
                    m.severity,
                )
            })
            .collect();
        let line_w = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
        let col_w = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
        let label = |severity: Severity| match severity {
            Severity::Error => ("error", "31"),
            Severity::Warning => ("warning", "33"),
        };
        let kind_width =
            |can_fix: bool, severity| label(severity).0.len() + if can_fix { 2 } else { 0 };
        let kind_w = rows.iter().map(|r| kind_width(r.2, r.5)).max().unwrap_or(0);
        let msg_w = rows.iter().map(|r| cell_width(&r.3)).max().unwrap_or(0);
        for (line, column, can_fix, message, rule, severity) in &rows {
            let position = format!("{line:>line_w$}:{}", pad(column, col_w));
            let (word, code) = label(*severity);
            let mark = if *can_fix {
                paint(color, "1;32", "✓ ")
            } else {
                String::new()
            };
            let kind = format!("{mark}{}", paint(color, code, word));
            let kind_pad = " ".repeat(kind_w - kind_width(*can_fix, *severity));
            let _ = writeln!(
                out,
                "  {}  {kind}{kind_pad}  {}  {}",
                paint(color, "90", &position),
                pad(message, msg_w),
                paint(color, "90", rule)
            );
        }
        out.push('\n');
    }
    if total == 0 {
        return String::new();
    }
    let errors = report.error_count();
    out.push_str(&paint(
        color,
        if errors == 0 { "1;33" } else { "1;31" },
        &format!(
            "✖ {} ({}, {}, 0 infos)\n",
            noun(total, "problem"),
            noun(errors, "error"),
            noun(report.warning_count(), "warning"),
        ),
    ));
    if fixable > 0 {
        out.push_str(&paint(
            color,
            "1;32",
            &format!("✓ {}.\n", noun(fixable, "fixable problem")),
        ));
        out.push_str("Try to run: $ puzzle lint --fix\n");
    }
    out
}
