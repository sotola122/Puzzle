//! Code colouring with `syntect`, using the highlight theme made from the document's colour theme.

use std::io::Cursor;
use std::sync::LazyLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::html::{IncludeBackground, styled_line_to_highlighted_html};
use syntect::parsing::{SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

pub(crate) struct Highlighter {
    theme: Theme,
}

impl Highlighter {
    pub(crate) fn new(tm_theme: &[u8]) -> Result<Self, String> {
        let theme = ThemeSet::load_from_reader(&mut Cursor::new(tm_theme))
            .map_err(|e| format!("highlight.tmTheme cannot be read: {e}"))?;
        Ok(Highlighter { theme })
    }

    /// The syntax of a fence language name (`rust`, `sh`, `c++`, `ps1`), if there is one.
    pub(crate) fn syntax(language: &str) -> Option<&'static SyntaxReference> {
        let language = language.trim().to_ascii_lowercase();
        let token = match language.as_str() {
            "shell" | "shellscript" | "zsh" | "console" | "shellsession" => "sh",
            "powershell" | "pwsh" => "ps1",
            "c++" => "cpp",
            "c#" | "csharp" => "cs",
            "rust" => "rs",
            "yml" => "yaml",
            "javascript" => "js",
            "typescript" => "ts",
            "python" => "py",
            "markdown" => "md",
            "" | "text" | "plain" | "plaintext" | "txt" => return None,
            other => other,
        };
        let set = &*SYNTAXES;
        set.find_syntax_by_token(token)
            .or_else(|| set.find_syntax_by_extension(token))
            .filter(|s| s.name != "Plain Text")
    }

    /// `code` as coloured HTML (`<span style="color:#rrggbb">…</span>`), escaped. The text is
    /// kept exactly, including line breaks. `None` when the highlighter fails on a line.
    pub(crate) fn highlight(&self, syntax: &SyntaxReference, code: &str) -> Option<String> {
        Some(self.highlight_lines(syntax, code)?.concat())
    }

    /// The same, one string per line; each keeps its line break.
    pub(crate) fn highlight_lines(
        &self,
        syntax: &SyntaxReference,
        code: &str,
    ) -> Option<Vec<String>> {
        let mut lines = HighlightLines::new(syntax, &self.theme);
        LinesWithEndings::from(code)
            .map(|line| {
                let regions = lines.highlight_line(line, &SYNTAXES).ok()?;
                styled_line_to_highlighted_html(&regions, IncludeBackground::No).ok()
            })
            .collect()
    }
}

/// Reverses the escaping of element content: `&amp; &lt; &gt; &quot; &#39; &apos;` and numeric
/// references. Anything else is kept as written.
pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name.strip_prefix('#').and_then(|n| {
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => n.parse().ok(),
                    };
                    code.and_then(char::from_u32)
                }),
            };
            ch.map(|c| (c, end + 1))
        });
        if let Some((c, len)) = decoded {
            out.push(c);
            rest = &rest[len..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescapes_the_references_the_writers_produce() {
        assert_eq!(unescape("a&lt;b &amp;&amp; c&gt;d"), "a<b && c>d");
        assert_eq!(
            unescape("&quot;x&quot; &#39;y&#39; &#x41;&#66;"),
            "\"x\" 'y' AB"
        );
    }

    #[test]
    fn keeps_unknown_references_and_lone_ampersands() {
        assert_eq!(unescape("a & b &nope; &#xZZ; &"), "a & b &nope; &#xZZ; &");
        assert_eq!(unescape("&amp;lt;"), "&lt;");
    }

    #[test]
    fn finds_syntaxes_by_alias() {
        for name in [
            "rust",
            "RS",
            "sh",
            "bash",
            "shell",
            "console",
            "c++",
            "cpp",
            "powershell",
            "ps1",
            "json",
            "yaml",
            "toml",
            "python",
            "ts",
            "typescript",
            "markdown",
            "html",
        ] {
            assert!(Highlighter::syntax(name).is_some(), "{name}");
        }
        for name in ["", "text", "no-such-language"] {
            assert!(Highlighter::syntax(name).is_none(), "{name}");
        }
    }
}
