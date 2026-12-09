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

/// Rewrites the body fragment. Missing files are added to `diags`; the returned text is then
/// not to be used.
pub(crate) fn rewrite_body(
    body: &str,
    assets: &Assets,
    theme: &Theme,
    highlighter: &Highlighter,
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
        block.syntax = el
            .get_attribute("class")
            .and_then(|classes| {
                classes
                    .split_whitespace()
                    .find_map(|c| c.strip_prefix("language-").map(str::to_string))
            })
            .and_then(|language| Highlighter::syntax(&language));
        Ok(())
    });
    let colour = text!("pre > code", |chunk| {
        let mut block = block.borrow_mut();
        let Some(syntax) = block.syntax else {
            return Ok(());
        };
        block.text.push_str(chunk.as_str());
        if !chunk.last_in_text_node() {
            chunk.remove();
            return Ok(());
        }
        let source = unescape(&std::mem::take(&mut block.text));
        match highlighter.highlight(syntax, &source) {
            Some(html) => chunk.replace(&html, ContentType::Html),
            // Highlighting failed: put the text back as it was.
            None => chunk.replace(&escape(&source), ContentType::Html),
        }
        Ok(())
    });
    let settings = RewriteStrSettings::new()
        .append_element_content_handler(img)
        .append_element_content_handler(icon)
        .append_element_content_handler(lang)
        .append_element_content_handler(colour);
    rewrite_str(body, settings).map_err(|e| format!("the body cannot be rewritten: {e}"))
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
