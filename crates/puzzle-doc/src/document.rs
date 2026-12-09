//! `Document` and the options and outputs of `render`.

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use weavon_ast::Block;

use crate::assemble::{Assembled, LineMap};
use crate::front_matter::{self, Meta};
use crate::read;
use crate::render;

/// The output format of `Document::render`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Typst,
    Html,
}

/// Whether tables may break across pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Break {
    Auto,
    Keep,
}

/// Section numbering. `depth` counts levels from H2, 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbering {
    pub enabled: bool,
    pub depth: u8,
    /// The style of the source numbers removed from headings: `1.2.` when
    /// `true`, `1.2` otherwise (`[numbering] style`).
    pub dotted: bool,
}

/// Table of contents. `depth` counts levels from H2, 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toc {
    pub enabled: bool,
    pub depth: u8,
}

/// Table classification settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tables {
    pub default_break: Break,
    /// Whether `<!-- pdf-table: ... -->` comments are read.
    pub directives: bool,
    pub wide_columns: u32,
    pub long_cell: u32,
    pub multiline_cell: u32,
}

/// The width of the text area, which the table column widths are fitted to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Page {
    /// The text width of a portrait page.
    pub body_width_mm: f64,
    /// The text width of a landscape page (`landscape` tables).
    pub landscape_width_mm: f64,
}

impl Page {
    /// An A4 page with equal left and right margins: the landscape text width
    /// is the portrait one plus the difference of the sides (297 and 210 mm).
    #[must_use]
    pub fn a4(body_width_mm: f64) -> Page {
        Page {
            body_width_mm,
            landscape_width_mm: body_width_mm + (297.0 - 210.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderOptions {
    pub numbering: Numbering,
    pub toc: Toc,
    pub tables: Tables,
    pub page: Page,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            numbering: Numbering {
                enabled: true,
                depth: 4,
                dotted: true,
            },
            toc: Toc {
                enabled: true,
                depth: 3,
            },
            tables: Tables {
                default_break: Break::Auto,
                directives: true,
                wide_columns: 7,
                long_cell: 80,
                multiline_cell: 3,
            },
            page: Page::a4(160.0),
        }
    }
}

/// A fenced code block of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fence {
    /// The language: the first class of the code block, or empty.
    pub info: String,
    /// The text inside the fence.
    pub source: String,
    /// The opening fence line and column in the original file. `None` when the
    /// positions of the two parses could not be matched.
    pub span: Option<Span>,
}

/// What to put where a fence was.
#[derive(Debug, Clone, PartialEq)]
pub enum FenceOutput {
    /// Keep the code block.
    Code,
    /// A numbered figure; several images are stacked under one caption.
    Figure(Vec<Image>),
    /// Images without number or caption.
    Table(Vec<Image>),
    /// Raw HTML (HTML output only).
    Html(String),
    /// Output nothing.
    Failed,
}

/// An image file to place. `width` and `height` are in px.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub path: String,
    pub alt: String,
    pub width: f64,
    pub height: f64,
}

/// The rendered body of a document.
#[derive(Debug, Clone)]
pub struct Body {
    /// Typst: the markup that follows the template call. HTML: the body, with the table
    /// of contents first.
    pub text: String,
    /// Whether the document gets a table of contents.
    pub toc: bool,
    pub diagnostics: Diagnostics,
}

/// A parsed document. Holds the AST; `render` works on a copy.
#[derive(Debug, Clone)]
pub struct Document {
    pub(crate) blocks: Vec<Block>,
    pub(crate) fences: Vec<Fence>,
    pub(crate) meta: Meta,
    pub(crate) text: String,
    pub(crate) map: LineMap,
}

/// The comment that marks a page break between `parse` and `render`.
pub(crate) const PAGE_BREAK: &str = "<!-- puzzle:page-break -->";

pub fn parse(assembled: &Assembled) -> Result<Document, Diagnostics> {
    let mut lines: Vec<String> = assembled.text.split('\n').map(String::from).collect();

    let front = front_matter::cut(&mut lines);
    mark_page_breaks(&mut lines);
    let text = lines.join("\n");

    let mut diags = Diagnostics::new();
    let mut meta = Meta::default();
    if let Some((yaml, first_line)) = front {
        match front_matter::read(&yaml) {
            Ok(m) => meta = m,
            Err(e) => {
                let mut d = Diagnostic::new(
                    codes::E_DOC_FRONT_MATTER,
                    format!("front matter: {}", e.message),
                );
                if let Some(span) = assembled.map.span(first_line + e.line - 1, e.column) {
                    d = d.with_span(span);
                }
                diags.push(d);
            }
        }
    }
    let (blocks, fences) = match read::read(&text, &assembled.map) {
        Ok(r) => r,
        Err(e) => {
            diags.extend(e);
            return Err(diags);
        }
    };
    if diags.has_errors() {
        return Err(diags);
    }
    meta.title = render::first_title(&blocks);
    Ok(Document {
        blocks,
        fences,
        meta,
        text,
        map: assembled.map.clone(),
    })
}

/// Replaces a lone `---` between blank lines (outside fences) by a page-break comment.
/// The indentation stays so that a break inside a list item stays inside it.
fn mark_page_breaks(lines: &mut [String]) {
    use crate::scan::{Fences, LineKind};
    let mut fences = Fences::default();
    let outside: Vec<bool> = lines
        .iter()
        .map(|l| fences.step(l) == LineKind::Outside)
        .collect();
    let blank = |l: &String| l.trim().is_empty();
    for i in 1..lines.len().saturating_sub(1) {
        if !outside[i] || !blank(&lines[i - 1]) || !blank(&lines[i + 1]) {
            continue;
        }
        let t = lines[i].trim_end_matches([' ', '\t']);
        let rest = t.trim_start_matches(' ');
        if rest == "---" && t.len() - rest.len() <= 3 {
            let indent = t.len() - rest.len();
            lines[i] = format!("{}{PAGE_BREAK}", " ".repeat(indent));
        }
    }
}

impl Document {
    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    /// The fences in document order; `html` fences are not listed.
    pub fn fences(&self) -> &[Fence] {
        &self.fences
    }

    /// `fences` has one entry for each of `self.fences()`.
    pub fn render(&self, format: Format, opts: &RenderOptions, fences: &[FenceOutput]) -> Body {
        render::render(self, format, opts, fences)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(md: &str) -> Result<Document, Diagnostics> {
        parse(&Assembled::from_text(md))
    }

    #[test]
    fn document_is_send() {
        fn send<T: Send>() {}
        send::<Document>();
    }

    #[test]
    fn meta_and_title() {
        let d = doc("---\ndoc-id: X-1\nversion: 1.0\n---\n# 仕様書  の   題\n\n本文\n").unwrap();
        assert_eq!(d.meta().doc_id.as_deref(), Some("X-1"));
        assert_eq!(d.meta().version.as_deref(), Some("1.0"));
        assert_eq!(d.meta().title, "仕様書 の 題");
    }

    #[test]
    fn no_h1_gives_empty_title_and_is_not_an_error() {
        assert_eq!(doc("## a\n").unwrap().meta().title, "");
    }

    #[test]
    fn front_matter_error_has_a_position() {
        let err = doc("# x\n").map(|_| ()).err();
        assert!(err.is_none());
        let err = doc("---\nauthor: a\nversion: [1]\n---\n# x\n")
            .err()
            .unwrap();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_DOC_FRONT_MATTER);
        assert_eq!(d.span.as_ref().unwrap().line, 3);
    }

    #[test]
    fn unclosed_front_matter_is_not_front_matter() {
        let d = doc("---\nversion: 1\n# x\n").unwrap();
        assert_eq!(d.meta().version, None);
    }

    #[test]
    fn page_break_marks() {
        let mut l: Vec<String> = [
            "a", "", "---", "", "b", "---", "c", "", "***", "", "```", "", "---", "", "```", "",
            "  ---  ", "",
        ]
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
        mark_page_breaks(&mut l);
        assert_eq!(l[2], PAGE_BREAK);
        assert_eq!(l[5], "---", "setext heading underline");
        assert_eq!(l[8], "***");
        assert_eq!(l[12], "---", "inside a fence");
        assert_eq!(l[16], format!("  {PAGE_BREAK}"));
    }

    #[test]
    fn first_and_last_lines_are_not_page_breaks() {
        let mut l: Vec<String> = ["---", "", "x", "", "---"]
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        mark_page_breaks(&mut l);
        assert_eq!(l[0], "---");
        assert_eq!(l[4], "---");
    }
}
