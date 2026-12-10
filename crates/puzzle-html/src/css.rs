//! The `<style>` blocks: theme variables, the theme CSS and the `[html] stylesheets` files.
//! `url(...)` references are embedded as `data:` URIs.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use puzzle_theme::{CodeStyle, TemplateInputs, Theme};
use regex::Regex;

use crate::assets::{Assets, Lookup, dir_of};

static URL: LazyLock<Regex> = LazyLock::new(|| {
    crate::static_regex(r#"(?i)url\(\s*(?:"([^"]*)"|'([^']*)'|([^)\s"']*))\s*\)"#)
});
static SCHEME: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r"^[A-Za-z][A-Za-z0-9+.\-]*:"));

/// Where a stylesheet comes from; decides how its relative `url(...)` are read.
pub(crate) enum Origin<'a> {
    /// `html/theme.css` of the theme; relative URLs name files under the theme's `html/`.
    Theme(&'a Theme),
    /// A file of `[html] stylesheets`; relative URLs are relative to the file.
    File(&'a Path),
}

impl Origin<'_> {
    fn label(&self) -> PathBuf {
        match self {
            Origin::Theme(theme) => PathBuf::from(format!("{}/html/theme.css", theme.id())),
            Origin::File(path) => path.to_path_buf(),
        }
    }
}

/// `:root { … }` with the colour of every role, the font stacks and the document's accent colours.
/// A stylesheet reads the roles as `var(--<role>)`: `--ink`, `--mute`, `--faint`, `--accent`,
/// `--accent2`, `--confidential`, `--rule`, `--surface`, `--code`, `--tint`, `--watermark` and
/// `--alert-note` … `--alert-caution`; and the fonts as `--font-body`, `--font-heading`,
/// `--font-mono`. The accent colours and the confidentiality colour are the document's own.
pub(crate) fn variables(inputs: &TemplateInputs, _theme: &Theme) -> String {
    let fonts = &inputs.fonts;
    let mut out = String::from(":root {\n");
    for (name, value) in inputs.colors.named() {
        let value = match name {
            "accent" => inputs.accent,
            "accent2" => inputs.accent2,
            "confidential" => inputs.confidential_color,
            _ => value,
        };
        let _ = writeln!(out, "  --{name}: {value};");
    }
    let _ = write!(
        out,
        "  --font-body: {};\n  --font-heading: {};\n  --font-mono: {};\n",
        font_stack(&fonts.body, "sans-serif"),
        font_stack(&fonts.heading, "sans-serif"),
        font_stack(&fonts.mono, "monospace"),
    );
    if inputs.components.code == CodeStyle::Dark {
        let dark = inputs.colors.dark_code();
        let _ = write!(
            out,
            "  --code-dark-ground: {};\n  --code-dark-text: {};\n  --code-dark-faint: {};\n  --code-dark-rule: {};\n",
            dark.ground, dark.text, dark.faint, dark.rule
        );
    }
    out.push_str("}\n");
    out
}

fn font_stack(families: &[String], generic: &str) -> String {
    let mut stack: Vec<String> = families
        .iter()
        .map(|f| {
            let clean: String = f
                .chars()
                .filter(|c| !c.is_control())
                .flat_map(|c| match c {
                    '"' | '\\' => vec!['\\', c],
                    c => vec![c],
                })
                .collect();
            format!("\"{clean}\"")
        })
        .collect();
    stack.push(generic.to_string());
    stack.join(", ")
}

/// Reads a stylesheet file and embeds its `url(...)` files. Failures go to `diags`.
pub(crate) fn load_stylesheet(
    path: &Path,
    assets: &Assets,
    diags: &mut Diagnostics,
) -> Option<String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => {
            diags.push(
                Diagnostic::new(
                    codes::E_HTML_RENDER,
                    format!("stylesheet {} cannot be read: {e}", path.display()),
                )
                .with_hint("check `[html] stylesheets` in config/build-profile.toml"),
            );
            return None;
        }
    };
    Some(inline_urls(&text, &Origin::File(path), assets, diags))
}

/// Replaces every `url(...)` that names a file with a `data:` URI. External URLs, `data:` URIs
/// and fragments stay as they are. A `?query` or `#fragment` after a relative path is dropped.
#[allow(clippy::expect_used, reason = "invariant: one alternative matched")]
pub(crate) fn inline_urls(
    css: &str,
    origin: &Origin,
    assets: &Assets,
    diags: &mut Diagnostics,
) -> String {
    let comments = comment_ranges(css);
    let mut out = String::with_capacity(css.len());
    let mut last = 0;
    for caps in URL.captures_iter(css) {
        let whole = crate::group(&caps, 0);
        if comments
            .iter()
            .any(|(s, e)| *s <= whole.start() && whole.start() < *e)
        {
            continue;
        }
        let value = caps
            .get(1)
            .or_else(|| caps.get(2))
            .or_else(|| caps.get(3))
            .expect("one alternative matched");
        let url = value.as_str().trim();
        let lookup = if url.is_empty()
            || url.starts_with('#')
            || url.starts_with("//")
            || SCHEME.is_match(url)
        {
            Lookup::Other
        } else if url.starts_with('/') {
            assets.embed_virtual(url)
        } else {
            let file = url.split(['?', '#']).next().unwrap_or(url);
            match origin {
                Origin::Theme(_) => assets.embed_theme_relative(file),
                Origin::File(path) => assets.embed_beside(&dir_of(path), file),
            }
        };
        match lookup {
            Lookup::Other => {}
            Lookup::Found(uri) => {
                out.push_str(&css[last..whole.start()]);
                let _ = write!(out, "url(\"{uri}\")");
                last = whole.end();
            }
            Lookup::Failed(message) => {
                let (line, column) = line_column(css, value.start());
                diags.push(
                    Diagnostic::new(codes::E_HTML_RENDER, format!("url({url}): {message}"))
                        .with_span(Span {
                            file: origin.label(),
                            line,
                            column,
                        }),
                );
            }
        }
    }
    out.push_str(&css[last..]);
    out
}

/// Byte ranges of `/* … */` comments (an unterminated one runs to the end).
fn comment_ranges(css: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(start) = css[from..].find("/*").map(|i| i + from) {
        let end = css[start + 2..]
            .find("*/")
            .map_or(css.len(), |i| start + 2 + i + 2);
        ranges.push((start, end));
        from = end;
    }
    ranges
}

fn line_column(text: &str, offset: usize) -> (u32, u32) {
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line as u32, column as u32)
}

/// CSS text for a `<style>` element: a `</style` inside it would end the element early.
pub(crate) fn for_style_element(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.to_ascii_lowercase().find("</style") {
        out.push_str(&rest[..at]);
        out.push_str("<\\/style");
        rest = &rest[at + "</style".len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_end_of_a_style_element() {
        assert_eq!(
            for_style_element("a{}</STYLE><b>x</style >"),
            "a{}<\\/style><b>x<\\/style >"
        );
        assert_eq!(for_style_element("p{color:red}"), "p{color:red}");
    }

    #[test]
    fn finds_line_and_column() {
        assert_eq!(line_column("a\nbc url(x)", 7), (2, 6));
        assert_eq!(line_column("あい(", 6), (1, 3));
    }

    #[test]
    fn finds_comments() {
        assert_eq!(comment_ranges("a/*b*/c/*d"), [(1, 6), (7, 10)]);
    }

    #[test]
    fn quotes_font_names_for_css() {
        assert_eq!(
            font_stack(&["Noto \"Sans\"".into(), "Inter".into()], "sans-serif"),
            "\"Noto \\\"Sans\\\"\", \"Inter\", sans-serif"
        );
    }
}
