//! The body pass: `<img src>` files become `data:` URIs, alert icon markers become inline SVG
//! and `pre > code` blocks are coloured.

use std::cell::RefCell;

use lol_html::html_content::ContentType;
use lol_html::{RewriteStrSettings, element, rewrite_str, text};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::Theme;
use syntect::parsing::SyntaxReference;

use crate::assets::{Assets, Lookup};
use crate::highlight::{Highlighter, unescape};

/// The code block being read: the syntax of its language and the text seen so far.
#[derive(Default)]
struct CodeBlock {
    syntax: Option<&'static SyntaxReference>,
    text: String,
}

/// What the body pass does to the code blocks beyond colouring them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CodeOptions {
    /// Wrap every line in `<span class="ln">`; the numbers themselves are CSS counters, so
    /// copying the code does not copy them.
    pub numbers: bool,
    /// Put the name of the language, when the block has one, in a `<span class="code-lang">`
    /// before the code.
    pub label: bool,
}

/// Rewrites the body fragment. Missing files are added to `diags`; the returned text is then
/// not to be used.
pub(crate) fn rewrite_body(
    body: &str,
    assets: &Assets,
    theme: &Theme,
    highlighter: &Highlighter,
    code: CodeOptions,
    diags: &RefCell<Diagnostics>,
) -> Result<String, String> {
    let block = RefCell::new(CodeBlock::default());
    let img = element!("img[src]", |el| {
        let src = el.get_attribute("src").unwrap_or_default();
        match assets.embed_virtual(&src) {
            Lookup::Other => {}
            Lookup::Found(uri) => el.set_attribute("src", &uri)?,
            Lookup::Failed(message) => diags.borrow_mut().push(
                Diagnostic::new(codes::E_HTML_RENDER, format!("image {src}: {message}")).with_hint(
                    "images are read from the target, the diagram output and the workspace",
                ),
            ),
        }
        Ok(())
    });
    let icon = element!("span[data-alert-icon]", |el| {
        let kind = el.get_attribute("data-alert-icon").unwrap_or_default();
        match theme.alert_icon(&kind).and_then(inline_icon) {
            Some(svg) => el.replace(&svg, ContentType::Html),
            None => diags.borrow_mut().push(
                Diagnostic::new(
                    codes::E_HTML_RENDER,
                    format!("alert icon {kind}: no usable icons/alert-{kind}.svg in the theme"),
                )
                .with_hint("the file must be an SVG with an <svg> root element"),
            ),
        }
        Ok(())
    });
    let lang = element!("pre > code", |el| {
        let mut block = block.borrow_mut();
        block.text.clear();
        let language = el.get_attribute("class").and_then(|classes| {
            classes
                .split_whitespace()
                .find_map(|c| c.strip_prefix("language-").map(str::to_string))
        });
        if code.label
            && let Some(name) = language.as_deref().filter(|l| !l.is_empty())
        {
            el.before(
                &format!("<span class=\"code-lang\">{}</span>", escape(name)),
                ContentType::Html,
            );
        }
        block.syntax = language.and_then(|language| Highlighter::syntax(&language));
        Ok(())
    });
    let colour = text!("pre > code", |chunk| {
        let mut block = block.borrow_mut();
        if block.syntax.is_none() && !code.numbers {
            return Ok(());
        }
        block.text.push_str(chunk.as_str());
        if !chunk.last_in_text_node() {
            chunk.remove();
            return Ok(());
        }
        let source = unescape(&std::mem::take(&mut block.text));
        chunk.replace(
            &code_html(highlighter, block.syntax, &source, code.numbers),
            ContentType::Html,
        );
        Ok(())
    });
    let settings = RewriteStrSettings::new()
        .append_element_content_handler(img)
        .append_element_content_handler(icon)
        .append_element_content_handler(lang)
        .append_element_content_handler(colour);
    rewrite_str(body, settings).map_err(|e| format!("the body cannot be rewritten: {e}"))
}

/// The content of a code block: coloured when the language has a syntax, one `.ln` span per line
/// when the lines are numbered. When the highlighter fails the text goes back as it was.
fn code_html(
    highlighter: &Highlighter,
    syntax: Option<&'static SyntaxReference>,
    source: &str,
    numbers: bool,
) -> String {
    if !numbers {
        return syntax
            .and_then(|syntax| highlighter.highlight(syntax, source))
            .unwrap_or_else(|| escape(source));
    }
    let lines = syntax
        .and_then(|syntax| highlighter.highlight_lines(syntax, source))
        .unwrap_or_else(|| source.split_inclusive('\n').map(escape).collect());
    let mut out = String::with_capacity(source.len() * 2);
    for line in lines {
        out.push_str("<span class=\"ln\">");
        out.push_str(&line);
        out.push_str("</span>");
    }
    out
}

/// The icon as an inline element: the XML declaration and doctype are dropped, and the root
/// gets the class the theme CSS sizes, `aria-hidden` (the label next to it says the same)
/// and `focusable="false"`.
fn inline_icon(svg: &str) -> Option<String> {
    let start = svg.find("<svg")?;
    let root_end = start + "<svg".len();
    // `<svg` must end the tag name: `<svgx>` is not an SVG root.
    if !svg[root_end..].starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/') {
        return None;
    }
    let mut out = String::with_capacity(svg.len() + 64);
    out.push_str("<svg class=\"markdown-alert-icon\" aria-hidden=\"true\" focusable=\"false\"");
    out.push_str(svg[root_end..].trim_end());
    Some(out)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
