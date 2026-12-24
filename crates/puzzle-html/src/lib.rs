//! HTML finishing: page skeleton, code colouring, CSS and image embedding.
//!
//! [`render`] takes the HTML body that `puzzle-doc` wrote (the table of contents, section and
//! figure numbers are already in it) and returns one self-contained HTML file: the theme's
//! stylesheet (after the shared rules of the component styles) and the `[html] stylesheets` are
//! inlined, images are `data:` URIs, `pre > code` blocks with a `language-*` class are coloured
//! by `syntect` with the highlight theme made from the document's colour theme (the dark one for
//! the `dark` code style), and the lines of a code block are numbered when the profile says so.
//! The styles of alerts, code blocks and tables are named on `<main>` for the CSS. There is no
//! cover pattern, stamp or watermark.

mod assets;
mod css;
mod highlight;
mod page;
mod rewrite;
mod text;

use std::cell::RefCell;
use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::{CodeStyle, Roots, TemplateInputs, Theme};

use crate::assets::Assets;
use crate::css::Origin;
use crate::highlight::Highlighter;
use crate::rewrite::CodeOptions;

pub use text::{PageText, TextBlock, page_text};

/// Everything `render` needs.
#[derive(Debug)]
pub struct HtmlJob<'a> {
    /// The body of `puzzle_doc::Document::render(Format::Html, …)`.
    pub body: &'a str,
    pub inputs: &'a TemplateInputs,
    pub theme: &'a Theme,
    /// `[html] stylesheets`, in order, added after the theme's CSS. Absolute paths, or paths
    /// relative to the working directory; the caller resolves them against the workspace.
    pub stylesheets: &'a [PathBuf],
    /// Where `/target/…`, `/gen/…` and `/workspace/…` in the body point to.
    pub roots: Roots<'a>,
}

/// Builds the HTML file. Every missing image or stylesheet is reported (`E_HTML_RENDER`); the
/// text is returned only when there is none. The result depends on the job only.
pub fn render(job: &HtmlJob) -> Result<String, Diagnostics> {
    let mut diags = Diagnostics::new();
    let assets = Assets::new(job.roots, job.theme);

    let components = &job.inputs.components;
    let dark = components.code == CodeStyle::Dark;
    let highlight_theme = if dark {
        job.inputs.colors.highlight_theme_dark()
    } else {
        job.inputs.colors.highlight_theme()
    };
    let code = CodeOptions {
        numbers: components.line_numbers.html,
        label: components.language_label || components.code == CodeStyle::Header,
    };
    let highlighter = match Highlighter::new(highlight_theme.as_bytes()) {
        Ok(h) => Some(h),
        Err(message) => {
            diags.push(Diagnostic::new(
                codes::E_THEME_INVALID,
                format!("theme {}: {message}", job.theme.id()),
            ));
            None
        }
    };

    // The rules of the component styles come first: the design's stylesheet gives them their
    // values, and may override them.
    let mut styles = vec![css::variables(job.inputs, job.theme)];
    styles.push(job.theme.component_css().to_owned());
    styles.push(css::inline_urls(
        job.theme.css(),
        &Origin::Theme(job.theme),
        &assets,
        &mut diags,
    ));
    for path in job.stylesheets {
        styles.extend(css::load_stylesheet(path, &assets, &mut diags));
    }

    let body_diags = RefCell::new(Diagnostics::new());
    let body = match &highlighter {
        Some(h) => {
            match rewrite::rewrite_body(job.body, &assets, job.theme, h, code, &body_diags) {
                Ok(body) => body,
                Err(message) => {
                    diags.push(Diagnostic::new(codes::E_HTML_RENDER, message));
                    String::new()
                }
            }
        }
        None => String::new(),
    };
    diags.extend(body_diags.into_inner());

    if diags.has_errors() {
        return Err(diags);
    }
    Ok(page::page(job.inputs, &styles, &body))
}

/// Compiles a regex literal. The literals are constants exercised by the tests,
/// so a failure here is a programming error, not an input error.
#[allow(
    clippy::expect_used,
    reason = "regex literals are compile-time constants checked by the test suite"
)]
pub(crate) fn static_regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("invalid regex literal")
}

/// Returns capture group `index`, which the calling pattern guarantees to
/// have matched.
#[allow(
    clippy::expect_used,
    reason = "callers pass a group that exists in, and always participates in, their pattern"
)]
pub(crate) fn group<'t>(caps: &regex::Captures<'t>, index: usize) -> regex::Match<'t> {
    caps.get(index)
        .expect("capture group participates in the match")
}
