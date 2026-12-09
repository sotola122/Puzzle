//! HTML strings that are written by hand: code blocks, alert titles, the table of contents.

/// Escapes text for element content.
pub(crate) fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escapes text for a double-quoted attribute value.
pub(crate) fn esc_attr(text: &str) -> String {
    esc(text).replace('"', "&quot;")
}

/// `<pre><code class="language-x">…</code></pre>`; puzzle-html colours it.
pub(crate) fn code_block(language: Option<&str>, code: &str) -> String {
    let class = language.map_or_default(|l| format!(" class=\"language-{}\"", esc_attr(l)));
    format!("<pre><code{class}>{}</code></pre>", esc(code))
}

/// `<p class="markdown-alert-title"><span class="markdown-alert-icon" data-alert-icon="note"></span>Note: 題</p>`.
///
/// The empty `span` marks where the icon of `kind` goes; `puzzle-html` replaces it with the
/// theme's `icons/alert-<kind>.svg`.
pub(crate) fn alert_title(kind: &str, label: &str, title: &str) -> String {
    let text = if title.is_empty() {
        label.to_string()
    } else {
        format!("{label}: {title}")
    };
    format!(
        "<p class=\"markdown-alert-title\"><span class=\"markdown-alert-icon\" data-alert-icon=\"{}\"></span>{}</p>",
        esc_attr(kind),
        esc(&text)
    )
}

/// One heading of the table of contents.
pub(crate) struct TocEntry {
    /// 1 for a chapter.
    pub level: u8,
    pub id: String,
    pub label: String,
}

/// `<nav id="toc">` with `ul` lists nested by heading level.
pub(crate) fn toc(entries: &[TocEntry]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut levels: Vec<u8> = Vec::new();
    let mut last_depth = 0usize;
    for e in entries {
        while levels.last().is_some_and(|l| *l >= e.level) {
            levels.pop();
        }
        levels.push(e.level);
        let depth = levels.len();
        if depth > last_depth {
            parts.extend((last_depth..depth).map(|_| "<ul>".to_string()));
        } else {
            parts.push("</li>".to_string());
            parts.extend((depth..last_depth).map(|_| "</ul></li>".to_string()));
        }
        parts.push(format!(
            "<li><a href=\"#{}\">{}</a>",
            esc_attr(&e.id),
            esc(&e.label)
        ));
        last_depth = depth;
    }
    parts.push("</li>".to_string());
    parts.extend((1..last_depth).map(|_| "</ul></li>".to_string()));
    parts.push("</ul>".to_string());
    format!(
        "<nav id=\"toc\" role=\"doc-toc\">\n<p class=\"toc-title\">目次</p>\n{}\n</nav>",
        parts.join("")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(level: u8, id: &str, label: &str) -> TocEntry {
        TocEntry {
            level,
            id: id.into(),
            label: label.into(),
        }
    }

    #[test]
    fn code_block_escapes() {
        assert_eq!(
            code_block(Some("c"), "a<b && c>d"),
            "<pre><code class=\"language-c\">a&lt;b &amp;&amp; c&gt;d</code></pre>"
        );
        assert_eq!(code_block(None, "x"), "<pre><code>x</code></pre>");
    }

    #[test]
    fn toc_nesting() {
        let html = toc(&[
            e(1, "a", "1 A"),
            e(2, "b", "1.1 B"),
            e(2, "c", "1.2 C"),
            e(1, "d", "2 D"),
        ]);
        assert!(html.contains(
            "<ul><li><a href=\"#a\">1 A</a><ul><li><a href=\"#b\">1.1 B</a></li><li><a href=\"#c\">1.2 C</a></li></ul></li><li><a href=\"#d\">2 D</a></li></ul>"
        ), "{html}");
        assert!(
            html.starts_with(
                "<nav id=\"toc\" role=\"doc-toc\">\n<p class=\"toc-title\">目次</p>\n"
            )
        );
    }

    #[test]
    fn toc_ends_with_open_levels_closed() {
        let html = toc(&[e(1, "a", "A"), e(2, "b", "B"), e(3, "c", "C")]);
        assert!(
            html.contains("<li><a href=\"#c\">C</a></li></ul></li></ul></li></ul>"),
            "{html}"
        );
    }
}
