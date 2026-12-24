//! The HTML the preview adds around the build output: the diagnostics banner,
//! the live-reload script, and the pages for output that is not HTML.

use std::fmt::Write as _;
use std::path::Path;

use puzzle_diag::{Diagnostic, Diagnostics, Severity};

/// Escapes text for HTML content and attribute values. Newlines become `<br>`
/// so that the result stays on one line (it travels in a server-sent event).
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\r' => {}
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

/// `[CODE] message`, with `file:line:column` in front when the position is
/// known. The same text goes to the terminal and, escaped, to the banner.
pub(crate) fn describe(diagnostic: &Diagnostic, base: &Path) -> String {
    let mut out = String::new();
    if let Some(span) = &diagnostic.span {
        let file = span.file.strip_prefix(base).unwrap_or(&span.file);
        let _ = write!(out, "{}:{}:{}: ", file.display(), span.line, span.column);
    }
    let _ = write!(out, "[{}] {}", diagnostic.code, diagnostic.message);
    if let Some(hint) = &diagnostic.hint {
        let _ = write!(out, "\n  hint: {hint}");
    }
    out
}

/// The banner element. Empty (and hidden) when there is nothing to report.
/// The id is how the script finds it to replace it.
pub(crate) fn banner(diagnostics: &Diagnostics, base: &Path) -> String {
    if diagnostics.is_empty() {
        return r#"<div id="puzzle-banner" hidden></div>"#.to_string();
    }
    let class = if diagnostics.has_errors() {
        "error"
    } else {
        "warning"
    };
    let heading = if diagnostics.has_errors() {
        "Build failed. Showing the last good output."
    } else {
        "Built with warnings."
    };
    let mut out =
        format!(r#"<div id="puzzle-banner" class="{class}"><strong>{heading}</strong><ul>"#);
    for d in diagnostics {
        let level = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let _ = write!(
            out,
            r#"<li class="{level}">{}</li>"#,
            escape(&describe(d, base))
        );
    }
    out.push_str("</ul></div>");
    out
}

const STYLE: &str = "<style>\
#puzzle-banner{position:fixed;left:0;right:0;bottom:0;max-height:40vh;overflow:auto;\
margin:0;padding:.6em 1em;font:13px/1.5 ui-monospace,monospace;z-index:2147483647;\
color:#fff;box-sizing:border-box}\
#puzzle-banner.error{background:#a31515}#puzzle-banner.warning{background:#8a5a00}\
#puzzle-banner ul{margin:.3em 0 0;padding-left:1.4em}\
#puzzle-banner[hidden]{display:none}\
</style>";

fn script(generation: u64) -> String {
    format!(
        "<script>(function(){{var g={generation};var es=new EventSource('/events');\
es.addEventListener('hello',function(e){{if(Number(e.data)!==g)location.reload();}});\
es.addEventListener('reload',function(){{location.reload();}});\
es.addEventListener('failed',function(e){{var b=document.getElementById('puzzle-banner');\
if(b)b.outerHTML=e.data;}});}})();</script>"
    )
}

/// Adds the banner, its style and the reload script to a finished HTML page.
pub(crate) fn inject(html: &str, generation: u64, banner: &str) -> String {
    insert(html, &format!("{STYLE}{banner}{}", script(generation)))
}

/// What the script of a review page has to know.
#[derive(Debug, serde::Serialize)]
pub(crate) struct ReviewConfig<'a> {
    pub target: &'a str,
    /// The build of the server when the page was sent.
    pub generation: u64,
    /// The build the text of the page came from.
    pub text: u64,
    /// Sent back with every change.
    pub token: &'a str,
}

/// Adds the banner and the review panel to a page of `puzzle review`.
pub(crate) fn inject_review(html: &str, banner: &str, config: &ReviewConfig) -> String {
    // A `<` in a string could end the script element.
    let config = serde_json::json!(config)
        .to_string()
        .replace('<', "\\u003c");
    insert(
        html,
        &format!(
            "{STYLE}<style>{}</style>{banner}\
<template id=\"puzzle-review-panel\"><style>{}</style></template>\
<script type=\"application/json\" id=\"puzzle-review-config\">{config}</script>\
<script>{}</script>",
            include_str!("review.css"),
            include_str!("review-panel.css"),
            include_str!("review.js"),
        ),
    )
}

/// Puts `addition` before the last `</body>` (or at the end when there is none).
fn insert(html: &str, addition: &str) -> String {
    let at = html
        .to_ascii_lowercase()
        .rfind("</body>")
        .unwrap_or(html.len());
    let mut out = String::with_capacity(html.len() + addition.len());
    out.push_str(&html[..at]);
    out.push_str(addition);
    out.push_str(&html[at..]);
    out
}

fn shell(title: &str, body: &str, generation: u64, banner: &str) -> String {
    let page = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title>\
<style>html,body{{height:100%;margin:0;font:16px/1.6 system-ui,sans-serif}}\
embed{{display:block;width:100%;height:100%;border:0}}p{{padding:1em}}</style>\
</head><body>{body}</body></html>",
        escape(title)
    );
    inject(&page, generation, banner)
}

/// The page for a build that wrote a PDF but no HTML.
pub(crate) fn pdf_page(title: &str, generation: u64, banner: &str) -> String {
    shell(
        title,
        &format!(r#"<embed src="/pdf?v={generation}" type="application/pdf">"#),
        generation,
        banner,
    )
}

/// The page before any build has produced output.
pub(crate) fn placeholder_page(title: &str, generation: u64, banner: &str) -> String {
    shell(
        title,
        "<p>No output yet. This page reloads when a build finishes.</p>",
        generation,
        banner,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_diag::Span;
    use std::path::PathBuf;

    fn error(message: &str) -> Diagnostic {
        Diagnostic::new("E_PDF_COMPILE", message)
    }

    #[test]
    fn escape_neutralises_markup_and_keeps_one_line() {
        assert_eq!(
            escape("<img src=x onerror=\"a('b')\">&\r\nnext"),
            "&lt;img src=x onerror=&quot;a(&#39;b&#39;)&quot;&gt;&amp;<br>next"
        );
    }

    #[test]
    fn describe_has_position_code_and_hint() {
        let d = error("boom")
            .with_span(Span {
                file: PathBuf::from("/w/docs/src/a.md"),
                line: 3,
                column: 9,
            })
            .with_hint("try again");
        assert_eq!(
            describe(&d, Path::new("/w")),
            "docs/src/a.md:3:9: [E_PDF_COMPILE] boom\n  hint: try again"
        );
        assert_eq!(describe(&error("x"), Path::new("/w")), "[E_PDF_COMPILE] x");
    }

    #[test]
    fn banner_escapes_every_diagnostic_text() {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(error("<script>alert(1)</script>").with_hint("<b>hint</b>"));
        let html = banner(&diagnostics, Path::new("/w"));
        assert!(!html.contains("<script>"), "{html}");
        assert!(!html.contains("<b>"), "{html}");
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains(r#"class="error""#));
        assert!(!html.contains('\n'));
    }

    #[test]
    fn banner_is_hidden_without_diagnostics_and_a_warning_without_errors() {
        let empty = banner(&Diagnostics::new(), Path::new("/w"));
        assert!(empty.contains("hidden"));
        let mut warnings = Diagnostics::new();
        warnings.push(Diagnostic::new("W_DOC_EXTRA_H1", "x"));
        let html = banner(&warnings, Path::new("/w"));
        assert!(html.contains(r#"class="warning""#), "{html}");
    }

    #[test]
    fn inject_goes_before_the_last_body_end_tag_whatever_its_case() {
        let out = inject(
            "<html><body>a</BODY></html>",
            7,
            "<div id=\"puzzle-banner\"></div>",
        );
        assert!(out.starts_with("<html><body>a<style>"));
        assert!(out.ends_with("</BODY></html>"));
        assert!(out.contains("var g=7;"));
        assert_eq!(out.matches("<script>").count(), 1);
    }

    #[test]
    fn inject_appends_when_there_is_no_body() {
        let out = inject("plain", 1, "");
        assert!(out.starts_with("plain<style>"));
        assert!(out.ends_with("</script>"));
    }

    #[test]
    fn a_review_page_has_its_values_as_data() {
        let config = ReviewConfig {
            target: "</script><b>",
            generation: 3,
            text: 2,
            token: "abc",
        };
        let out = inject_review(
            "<body>x</body>",
            "<div id=\"puzzle-banner\"></div>",
            &config,
        );
        assert!(out.contains(r#""text":2,"#), "{out}");
        assert!(!out.contains("</script><b>"));
        assert!(!include_str!("review.js").contains("</script"));
        assert!(!include_str!("review.css").contains("</style"));
        assert!(!include_str!("review-panel.css").contains("</style"));
        assert_eq!(out.matches("<script").count(), 2);
        assert!(out.ends_with("</script></body>"));
    }

    #[test]
    fn pdf_page_embeds_the_pdf_with_the_generation_as_cache_buster() {
        let page = pdf_page("A & B", 4, "");
        assert!(page.contains(r#"<embed src="/pdf?v=4""#));
        assert!(page.contains("<title>A &amp; B</title>"));
    }
}
