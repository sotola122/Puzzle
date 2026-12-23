//! The text of a rendered page as the browser sees it, and which part of it each located
//! block holds.

use std::cell::RefCell;
use std::rc::Rc;

use lol_html::html_content::Element;
use lol_html::{RewriteStrSettings, element, end_tag, rewrite_str, text};

use crate::highlight::unescape;

/// The text of `main.doc-body` without the table of contents. Offsets count UTF-16 units, as
/// the DOM does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageText {
    /// What the `textContent` of the page's text nodes gives, joined.
    pub text: Vec<u16>,
    /// The elements with a `data-src`, in document order; an outer one comes first.
    pub blocks: Vec<TextBlock>,
    /// Where each heading starts and what it says, white space folded.
    pub headings: Vec<(usize, String)>,
}

/// The part of the text one element holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBlock {
    pub start: usize,
    pub end: usize,
    /// `<file>:<first line>-<last line>` (`data-src`).
    pub source: String,
    /// The id and the `<file>:<line>` of the design model element the block shows.
    pub element: Option<(String, String)>,
}

#[derive(Default)]
struct Reader {
    page: PageText,
    /// How many elements of the table of contents are open.
    toc: usize,
    /// Text of the current text node that is not decoded yet: a chunk may end inside a
    /// character reference.
    pending: String,
}

impl Reader {
    /// Decodes the pending text and returns the offset after it.
    fn flush(&mut self) -> usize {
        let decoded = unescape(&std::mem::take(&mut self.pending));
        self.page.text.extend(decoded.encode_utf16());
        self.page.text.len()
    }
}

/// Calls `done` at the end tag of `el`. An element without one (`hr`) is left as it is.
fn at_end(el: &mut Element, done: impl FnOnce() + 'static) {
    if let Some(handlers) = el.end_tag_handlers() {
        let mut done = Some(done);
        handlers.push(end_tag!(move |_| {
            if let Some(done) = done.take() {
                done();
            }
            Ok(())
        }));
    }
}

/// Reads the text of a page [`crate::render`] made.
pub fn page_text(html: &str) -> Result<PageText, String> {
    let reader = Rc::new(RefCell::new(Reader::default()));
    let toc = element!("main.doc-body nav#toc", |el| {
        reader.borrow_mut().toc += 1;
        let reader = Rc::clone(&reader);
        at_end(el, move || reader.borrow_mut().toc -= 1);
        Ok(())
    });
    let blocks = element!("main.doc-body [data-src]", |el| {
        let mut open = reader.borrow_mut();
        let start = open.flush();
        let index = open.page.blocks.len();
        open.page.blocks.push(TextBlock {
            start,
            end: start,
            source: attribute(el, "data-src").unwrap_or_default(),
            element: attribute(el, "data-model").zip(attribute(el, "data-model-src")),
        });
        let reader = Rc::clone(&reader);
        at_end(el, move || {
            let mut open = reader.borrow_mut();
            let end = open.flush();
            open.page.blocks[index].end = end;
        });
        Ok(())
    });
    let headings = element!(
        "main.doc-body h1, main.doc-body h2, main.doc-body h3, main.doc-body h4, main.doc-body h5, main.doc-body h6",
        |el| {
            let mut open = reader.borrow_mut();
            if open.toc > 0 {
                return Ok(());
            }
            let start = open.flush();
            let reader = Rc::clone(&reader);
            at_end(el, move || {
                let mut open = reader.borrow_mut();
                let end = open.flush();
                let heading = String::from_utf16_lossy(&open.page.text[start..end]);
                let folded: Vec<&str> = heading.split_whitespace().collect();
                let folded = folded.join(" ");
                open.page.headings.push((start, folded));
            });
            Ok(())
        }
    );
    let text = text!("main.doc-body", |chunk| {
        let mut open = reader.borrow_mut();
        if open.toc == 0 {
            open.pending.push_str(chunk.as_str());
            if chunk.last_in_text_node() {
                open.flush();
            }
        }
        Ok(())
    });
    let settings = RewriteStrSettings::new()
        .append_element_content_handler(toc)
        .append_element_content_handler(blocks)
        .append_element_content_handler(headings)
        .append_element_content_handler(text);
    rewrite_str(html, settings).map_err(|e| format!("the page cannot be read: {e}"))?;
    let mut reader = reader.borrow_mut();
    reader.flush();
    Ok(std::mem::take(&mut reader.page))
}

/// The value of an attribute, decoded.
fn attribute(el: &Element, name: &str) -> Option<String> {
    el.get_attribute(name).map(|value| unescape(&value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_blocks_and_headings() {
        let page = page_text(
            "<title>no</title><main class=\"doc-body x\"><nav id=\"toc\"><h2>Contents</h2><a>1</a></nav>\
             <h2 data-src=\"a.md:1-1\">1.  A &amp;\n B</h2><p data-src=\"a.md:3-4\">x😀<b>y</b></p>\
             <hr data-src=\"a.md:5-5\"><table data-src=\"m.md:1-3\"><tr data-src=\"m.md:1-1\" data-model=\"r&quot;1\" data-model-src=\"model/m.yaml:4\"><td>z</td></tr></table></main><p>no</p>",
        )
        .unwrap();
        assert_eq!(String::from_utf16(&page.text).unwrap(), "1.  A &\n Bx😀yz");
        assert_eq!(page.headings, [(0, "1. A & B".to_owned())]);
        let ranges: Vec<(usize, usize, &str)> = page
            .blocks
            .iter()
            .map(|b| (b.start, b.end, b.source.as_str()))
            .collect();
        assert_eq!(
            ranges,
            [
                (0, 10, "a.md:1-1"),
                (10, 14, "a.md:3-4"),
                (14, 14, "a.md:5-5"),
                (14, 15, "m.md:1-3"),
                (14, 15, "m.md:1-1"),
            ]
        );
        assert_eq!(
            page.blocks[4].element,
            Some(("r\"1".to_owned(), "model/m.yaml:4".to_owned()))
        );
        assert_eq!(page.blocks[3].element, None);
    }
}
