//! The page skeleton: `<head>`, the header block (confidential mark, title, bibliography,
//! revision history) and the `<main>` that holds the body.

use puzzle_theme::TemplateInputs;
use std::fmt::Write as _;

use crate::css::for_style_element;

/// Escapes text for element content and double-quoted attribute values.
pub(crate) fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn present(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|v| !v.is_empty())
}

fn header(inputs: &TemplateInputs) -> String {
    let mut out = String::from("<header class=\"doc-header\">\n");
    if let Some(mark) = present(inputs.confidential.as_ref()) {
        let _ = writeln!(out, "<p class=\"doc-confidential\">{}</p>", esc(mark));
    }
    if !inputs.title.is_empty() {
        let _ = writeln!(out, "<h1 class=\"doc-title\">{}</h1>", esc(&inputs.title));
    }
    let rows = [
        ("文書番号", present(inputs.doc_id.as_ref())),
        ("版数", present(inputs.version.as_ref())),
        ("作成日", present(inputs.date.as_ref())),
        ("作成者", present(inputs.author.as_ref())),
        ("会社名", present(inputs.company.as_ref())),
        ("部署", present(inputs.department.as_ref())),
    ];
    if rows.iter().any(|(_, v)| v.is_some()) {
        out.push_str("<table class=\"doc-meta\">\n<tbody>\n");
        for (label, value) in rows {
            if let Some(value) = value {
                let _ = writeln!(
                    out,
                    "<tr><th scope=\"row\">{label}</th><td>{}</td></tr>",
                    esc(value)
                );
            }
        }
        out.push_str("</tbody>\n</table>\n");
    }
    if !inputs.features.is_empty() {
        // Shown by the datasheet theme; the other stylesheets hide it.
        out.push_str("<ul class=\"doc-features\">\n");
        for feature in &inputs.features {
            let _ = writeln!(out, "<li>{}</li>", esc(feature));
        }
        out.push_str("</ul>\n");
    }
    if !inputs.revisions.is_empty() {
        // The column for who made a revision appears only when a revision names someone.
        let with_author = inputs
            .revisions
            .iter()
            .any(|r| present(r.author.as_ref()).is_some());
        out.push_str(
            "<p class=\"doc-revisions-title\">改訂履歴</p>\n<table class=\"doc-revisions\">\n\
             <thead><tr><th>版</th><th>日付</th><th>内容</th>",
        );
        if with_author {
            out.push_str("<th>担当</th>");
        }
        out.push_str("</tr></thead>\n<tbody>\n");
        for r in &inputs.revisions {
            let _ = write!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td>",
                esc(&r.version),
                esc(&r.date),
                esc(&r.note)
            );
            if with_author {
                let _ = write!(out, "<td>{}</td>", esc(r.author.as_deref().unwrap_or("")));
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody>\n</table>\n");
    }
    out.push_str("</header>\n");
    out
}

/// `<main class="doc-body">` with the styles of the components, for the shared CSS to select.
fn main_open(inputs: &TemplateInputs) -> String {
    let c = &inputs.components;
    let numbers = if c.line_numbers.html {
        " data-code-numbers"
    } else {
        ""
    };
    let chapter_break = if c.chapter_break {
        " data-chapter-break"
    } else {
        ""
    };
    format!(
        "<main class=\"doc-body\" data-alert=\"{}\" data-code=\"{}\"{numbers} data-table=\"{}\" \
         data-heading=\"{}\"{chapter_break} data-caption=\"{}\" data-caption-position=\"{}\" \
         data-quote=\"{}\" data-list=\"{}\">\n",
        c.alert.name(),
        c.code.name(),
        c.table.name(),
        c.heading.name(),
        c.caption.name(),
        c.caption_position.name(),
        c.quote.name(),
        c.list.name()
    )
}

/// The whole document. `styles` are the CSS texts in order; `body` is the rewritten body.
pub(crate) fn page(inputs: &TemplateInputs, styles: &[String], body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 4096);
    out.push_str(
        "<!DOCTYPE html>\n<html lang=\"ja\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
    );
    let _ = writeln!(out, "<title>{}</title>", esc(&inputs.title));
    for css in styles {
        out.push_str("<style>\n");
        out.push_str(&for_style_element(css));
        if !css.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("</style>\n");
    }
    out.push_str("</head>\n<body>\n");
    out.push_str(&header(inputs));
    out.push_str(&main_open(inputs));
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text_and_attributes() {
        assert_eq!(esc("a<b>&\"c'"), "a&lt;b&gt;&amp;&quot;c&#39;");
    }
}
