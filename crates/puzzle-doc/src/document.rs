//! `Document` and the options and outputs of `render`.

use std::collections::HashSet;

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
    /// The site of each heading in `query_blocks` order; empty when unknown.
    pub(crate) heading_sites: Vec<read::HeadingSite>,
    /// The `#id` links in document order.
    pub(crate) links: Vec<read::HeadingLink>,
}

/// A link to a heading of the document that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    /// The link target without `#`.
    pub id: String,
    /// The ID of the heading that was probably meant.
    pub suggestion: Option<String>,
    /// Where the link starts in the original file, when known. The column counts characters.
    pub span: Option<Span>,
}

/// The title and the headings of a document, as the manuscript numbers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// The text of the first H1.
    pub title: String,
    /// H2 to H6 in document order. An H1 after the first counts as a chapter (level 2).
    pub headings: Vec<OutlineHeading>,
}

/// A heading of an [`Outline`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineHeading {
    /// 2 for a chapter to 6.
    pub level: u8,
    /// `7.4.1.` when the numbering is dotted, `7.4.1` otherwise; empty for a heading below
    /// the numbering depth, or when the numbering is disabled.
    pub number: String,
    /// The heading text as written in the Markdown (`` `code` ``, `**bold**` and so on),
    /// without the number written in the manuscript, the `#` marks and a `{#id}` block.
    /// When the source text cannot be cut out, the plain text of the heading.
    pub text: String,
    /// The index (in `headings`) of the nearest previous heading with a smaller level.
    pub parent: Option<usize>,
    /// The heading line in the original file, when known.
    pub span: Option<Span>,
}

/// The comment that marks a page break between `parse` and `render`.
pub(crate) const PAGE_BREAK: &str = "<!-- puzzle:page-break -->";

pub fn parse(assembled: &Assembled) -> Result<Document, Diagnostics> {
    parse_with(assembled, false)
}

/// [`parse`] for the HTML that is reviewed in the browser. The document renders to the same
/// text, and in [`Format::Html`] the elements say where they come from: `data-src` is
/// `<file>:<first line>-<last line>`, and `data-model` and `data-model-src` are the id and the
/// `<file>:<line>` of the design model element that a table row or a diagram shows. Not for
/// [`Format::Typst`].
pub fn parse_located(assembled: &Assembled) -> Result<Document, Diagnostics> {
    parse_with(assembled, true)
}

fn parse_with(assembled: &Assembled, located: bool) -> Result<Document, Diagnostics> {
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
    let read = match read::read(&text, &assembled.map, located) {
        Ok(r) => r,
        Err(e) => {
            diags.extend(e);
            return Err(diags);
        }
    };
    if diags.has_errors() {
        return Err(diags);
    }
    meta.title = render::first_title(&read.blocks);
    Ok(Document {
        blocks: read.blocks,
        fences: read.fences,
        meta,
        text,
        map: assembled.map.clone(),
        heading_sites: read.heading_sites,
        links: read.links,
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

/// The ID of `ids` that `id` was probably meant to be: the only one with the same letters
/// and digits, else the only one with the same section number in front (`12-…`).
fn suggest_id(id: &str, ids: &HashSet<String>) -> Option<String> {
    fn only<'a>(mut found: impl Iterator<Item = &'a String>) -> Option<String> {
        let first = found.next()?;
        found.next().is_none().then(|| first.clone())
    }
    fn number(id: &str) -> Option<&str> {
        let digits = id.split_once('-')?.0;
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
    }
    let letters = |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).collect() };
    let key = letters(id);
    only(ids.iter().filter(|other| letters(other) == key)).or_else(|| {
        let number_of_id = number(id)?;
        only(
            ids.iter()
                .filter(|other| number(other) == Some(number_of_id)),
        )
    })
}

/// Calls `f` for each block that section numbering walks, in document order: the
/// top-level blocks and the blocks inside block quotes, divs and lists. Tables,
/// definition lists, figures and headings inside them do not take part.
pub(crate) fn visit_numbered(blocks: &[Block], f: &mut impl FnMut(&Block)) {
    for b in blocks {
        f(b);
        match b {
            Block::BlockQuote(x) => visit_numbered(x, f),
            Block::Div(d) => visit_numbered(&d.1, f),
            Block::BulletList(items) => {
                for item in items {
                    visit_numbered(item, f);
                }
            }
            Block::OrderedList(o) => {
                for item in &o.1 {
                    visit_numbered(item, f);
                }
            }
            _ => {}
        }
    }
}

/// [`visit_numbered`] with mutable blocks.
pub(crate) fn visit_numbered_mut(blocks: &mut [Block], f: &mut impl FnMut(&mut Block)) {
    for b in blocks {
        f(b);
        match b {
            Block::BlockQuote(x) => visit_numbered_mut(x, f),
            Block::Div(d) => visit_numbered_mut(&mut d.1, f),
            Block::BulletList(items) => {
                for item in items {
                    visit_numbered_mut(item, f);
                }
            }
            Block::OrderedList(o) => {
                for item in &mut o.1 {
                    visit_numbered_mut(item, f);
                }
            }
            _ => {}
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

    /// The `#id` links that no heading answers to, in document order. The render reports
    /// the same ones as `W_DOC_LINK_UNRESOLVED`.
    pub fn broken_links(&self) -> Vec<BrokenLink> {
        let ids = render::heading_ids(self);
        self.links
            .iter()
            .filter(|(id, _)| !id.is_empty() && !ids.contains(id))
            .map(|(id, span)| BrokenLink {
                id: id.clone(),
                suggestion: suggest_id(id, &ids),
                span: span.clone(),
            })
            .collect()
    }

    /// `fences` has one entry for each of `self.fences()`.
    pub fn render(&self, format: Format, opts: &RenderOptions, fences: &[FenceOutput]) -> Body {
        render::render(self, format, opts, fences)
    }

    /// The title and the numbered headings, counted as `render` counts them for the HTML
    /// output: H2 is a chapter and the numbers go down to `numbering.depth`.
    pub fn outline(&self, numbering: &Numbering) -> Outline {
        let mut headings: Vec<OutlineHeading> = Vec::new();
        let mut sections = render::Sections::default();
        let mut index = 0;
        let title = render::title_index(&self.blocks);
        visit_numbered(&self.blocks, &mut |b| {
            let Block::Header(h) = b else { return };
            let at = index;
            index += 1;
            let (level, _, inlines) = &**h;
            // The first top-level H1 is the title; later ones and H1s in containers
            // are chapters, as `take_title` leaves them.
            if title.is_some_and(|i| std::ptr::eq(&raw const self.blocks[i], b)) {
                return;
            }
            let rel = ((*level).clamp(2, 6) - 1) as usize;
            let number = sections
                .heading(rel, *numbering)
                .map_or_else(String::new, |n| {
                    if numbering.dotted { format!("{n}.") } else { n }
                });
            let site = self.heading_sites.get(at);
            let text = match site.and_then(|s| s.source.as_deref()) {
                Some(source) => {
                    render::strip_number_text(source, rel, numbering.dotted).to_string()
                }
                None => render::Ctx::plain(&render::strip_number(
                    inlines.clone(),
                    rel,
                    numbering.dotted,
                )),
            };
            let level = rel as u8 + 1;
            let parent = headings.iter().rposition(|p| p.level < level);
            headings.push(OutlineHeading {
                level,
                number,
                text,
                parent,
                span: site.and_then(|s| s.span.clone()),
            });
        });
        Outline {
            title: self.meta.title.clone(),
            headings,
        }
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
    fn broken_links_have_positions_and_suggestions() {
        let d = doc(
            "# T\n\n## 1.2. 見出し（注）\n\n## 3. Alpha\n\n[ok](#3-alpha) [top](#) [a](#12-見出し（注）)\n\n- see [b](#3-beta) and [c][r]\n\n[r]: #nowhere\n",
        )
        .unwrap();
        let found: Vec<(String, Option<String>, u32)> = d
            .broken_links()
            .into_iter()
            .map(|l| (l.id, l.suggestion, l.span.unwrap().line))
            .collect();
        assert_eq!(
            found,
            [
                (
                    "12-見出し（注）".to_owned(),
                    Some("12-見出し注".to_owned()),
                    7
                ),
                ("3-beta".to_owned(), Some("3-alpha".to_owned()), 9),
                ("nowhere".to_owned(), None, 9),
            ]
        );
    }

    #[test]
    fn a_suggestion_needs_exactly_one_candidate() {
        let ids = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(suggest_id("2-x", &ids(&["2-a", "2-b"])), None);
        assert_eq!(suggest_id("a-b", &ids(&["ab", "a--b"])), None);
        assert_eq!(suggest_id("x", &ids(&["2-a"])), None);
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

    fn numbering(enabled: bool, depth: u8, dotted: bool) -> Numbering {
        Numbering {
            enabled,
            depth,
            dotted,
        }
    }

    const SPEC: &str = "# Gateway Spec\n\n## Overview\n\n### Purpose\n\n### Scope\n\n#### Detail\n\n## Layout\n\n### Parts\n";

    #[test]
    fn outline_has_title_levels_parents_and_dotted_numbers() {
        let o = doc(SPEC).unwrap().outline(&numbering(true, 4, true));
        assert_eq!(o.title, "Gateway Spec");
        let rows: Vec<(u8, &str, &str, Option<usize>)> = o
            .headings
            .iter()
            .map(|h| (h.level, h.number.as_str(), h.text.as_str(), h.parent))
            .collect();
        assert_eq!(
            rows,
            [
                (2, "1.", "Overview", None),
                (3, "1.1.", "Purpose", Some(0)),
                (3, "1.2.", "Scope", Some(0)),
                (4, "1.2.1.", "Detail", Some(2)),
                (2, "2.", "Layout", None),
                (3, "2.1.", "Parts", Some(4)),
            ]
        );
    }

    #[test]
    fn outline_numbers_without_a_trailing_dot() {
        let o = doc(SPEC).unwrap().outline(&numbering(true, 4, false));
        let numbers: Vec<&str> = o.headings.iter().map(|h| h.number.as_str()).collect();
        assert_eq!(numbers, ["1", "1.1", "1.2", "1.2.1", "2", "2.1"]);
    }

    #[test]
    fn outline_numbers_stop_at_the_depth_and_when_disabled() {
        let d = doc(SPEC).unwrap();
        let numbers = |n: Numbering| -> Vec<String> {
            d.outline(&n)
                .headings
                .into_iter()
                .map(|h| h.number)
                .collect()
        };
        assert_eq!(
            numbers(numbering(true, 2, true)),
            ["1.", "1.1.", "1.2.", "", "2.", "2.1."]
        );
        assert_eq!(
            numbers(numbering(true, 1, true)),
            ["1.", "", "", "", "2.", ""]
        );
        assert_eq!(numbers(numbering(false, 4, true)), ["", "", "", "", "", ""]);
    }

    #[test]
    fn outline_text_drops_the_manuscript_number() {
        let md =
            "# Spec\n\n## 1. Overview\n\n### 1.1. Purpose\n\n#### 3.4 GHz band\n\n## 2 Layout\n";
        let o = doc(md).unwrap().outline(&numbering(true, 4, true));
        let text: Vec<&str> = o.headings.iter().map(|h| h.text.as_str()).collect();
        // A number of another shape stays in the text.
        assert_eq!(text, ["Overview", "Purpose", "3.4 GHz band", "2 Layout"]);
        let o = doc(md).unwrap().outline(&numbering(true, 4, false));
        let text: Vec<&str> = o.headings.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(
            text,
            ["1. Overview", "1.1. Purpose", "3.4 GHz band", "Layout"]
        );
    }

    fn texts(md: &str, n: Numbering) -> Vec<String> {
        doc(md)
            .unwrap()
            .outline(&n)
            .headings
            .into_iter()
            .map(|h| h.text)
            .collect()
    }

    #[test]
    fn outline_text_keeps_the_inline_markdown_as_written() {
        let md = "# Spec\n\n## 7. Parts\n\n### 7.15. `sample_log` capacity\n\n#### 7.15.1. **Bold** term and *soft* one\n\n#### 7.15.2. [link](https://example.com) text\n";
        assert_eq!(
            texts(md, numbering(true, 4, true)),
            [
                "Parts",
                "`sample_log` capacity",
                "**Bold** term and *soft* one",
                "[link](https://example.com) text",
            ]
        );
    }

    #[test]
    fn outline_text_drops_closing_hashes_and_attribute_blocks() {
        let md = "# Spec\n\n## Alpha ##\n\n## Beta #hash\n\n## Gamma ### \n\n## Delta {#delta .wide}\n\n## `{x}` and {y}\n\n## Epsilon\\#\n";
        assert_eq!(
            texts(md, numbering(true, 4, true)),
            [
                "Alpha",
                "Beta #hash",
                "Gamma",
                "Delta",
                "`{x}` and {y}",
                "Epsilon\\#",
            ]
        );
    }

    #[test]
    fn outline_text_of_setext_and_container_headings() {
        let md = "Spec\n====\n\nFirst part\n----------\n\n> ## Quoted *one*\n\n- item\n\n  ### In list\n";
        let t = texts(md, numbering(true, 4, true));
        assert_eq!(t[0], "First part");
        assert_eq!(t[1], "Quoted *one*");
        assert_eq!(t[2], "In list");
    }

    #[test]
    fn outline_text_numbers_are_removed_from_the_source_text_too() {
        let md = "# Spec\n\n## 1. `a` b\n\n### 1.1 `c`\n\n## 2. 3.4 GHz\n";
        assert_eq!(
            texts(md, numbering(true, 4, true)),
            ["`a` b", "1.1 `c`", "3.4 GHz"]
        );
    }

    #[test]
    fn outline_counts_a_later_h1_as_a_chapter() {
        let o = doc("# Title\n\n## A\n\n# B\n\n## C\n")
            .unwrap()
            .outline(&numbering(true, 4, true));
        let rows: Vec<(u8, &str, &str)> = o
            .headings
            .iter()
            .map(|h| (h.level, h.number.as_str(), h.text.as_str()))
            .collect();
        assert_eq!(rows, [(2, "1.", "A"), (2, "2.", "B"), (2, "3.", "C")]);
    }

    #[test]
    fn outline_without_h1_has_an_empty_title() {
        let o = doc("## A\n").unwrap().outline(&numbering(true, 4, true));
        assert_eq!(o.title, "");
        assert_eq!(o.headings.len(), 1);
    }

    #[test]
    fn outline_matches_html_numbering_and_title() {
        let md = "> # Quoted\n\n# Title\n\n## Real\n\n- item\n\n  ### In list\n";
        let mut d = doc(md).unwrap();
        // The reader does not enable definition lists, so put a heading in one.
        let heading = Block::header(
            3,
            weavon_ast::Attr::default(),
            vec![weavon_ast::Inline::Str("In definition".into())],
        );
        d.blocks.push(Block::DefinitionList(vec![(
            vec![weavon_ast::Inline::Str("Term".into())],
            vec![vec![heading]],
        )]));
        let numbering = numbering(true, 4, false);
        let o = d.outline(&numbering);
        let rows: Vec<(&str, &str)> = o
            .headings
            .iter()
            .map(|h| (h.number.as_str(), h.text.as_str()))
            .collect();
        assert_eq!(rows, [("1", "Quoted"), ("2", "Real"), ("2.1", "In list")]);
        let opts = RenderOptions {
            numbering,
            ..RenderOptions::default()
        };
        let html = d.render(Format::Html, &opts, &[]).text;
        let rendered: Vec<&str> = html
            .split("<span class=\"sec-num\">")
            .skip(1)
            .filter_map(|s| s.split('<').next())
            .collect();
        let numbers: Vec<&str> = o.headings.iter().map(|h| h.number.as_str()).collect();
        assert_eq!(rendered, numbers, "{html}");
    }

    #[test]
    fn outline_headings_have_their_source_lines() {
        let o = doc(SPEC).unwrap().outline(&numbering(true, 4, true));
        let lines: Vec<Option<u32>> = o
            .headings
            .iter()
            .map(|h| h.span.as_ref().map(|s| s.line))
            .collect();
        assert_eq!(
            lines,
            [Some(3), Some(5), Some(7), Some(9), Some(11), Some(13)]
        );
        assert!(
            o.headings[0]
                .span
                .as_ref()
                .unwrap()
                .file
                .ends_with("index.md")
        );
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
