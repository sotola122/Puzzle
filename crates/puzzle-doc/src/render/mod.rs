//! `Document::render`: the AST transforms in a fixed order, then the writer.
//!
//! This module is the only one that knows the order:
//! title (1), page breaks (2), alerts (3), tables (4), fences (5), figures (6),
//! HTML and East Asian line breaks (7 and 0), heading numbers (8); HTML numbers,
//! figure numbers and the table of contents come last.

mod alert;
mod fence;
mod figure;
mod heading;
mod html_block;
mod inline;
mod locate;
mod number;
mod page_break;
mod table;
mod table_width;
mod title;

use std::collections::HashSet;

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use weavon_ast::walk::query_blocks;
use weavon_ast::{Attr, Block, Inline};
use weavon_core::shared::stringify;

use crate::document::{Body, Document, FenceOutput, Format, RenderOptions};
use crate::emit;
use crate::located;
use locate::Locator;

pub(crate) use heading::{strip_number, strip_number_text};
pub(crate) use number::Sections;
pub(crate) use title::{first_title, title_index};

/// State of one `render` call.
pub(crate) struct Ctx<'a> {
    fmt: Format,
    opts: &'a RenderOptions,
    doc: &'a Document,
    outs: &'a [FenceOutput],
    diags: Diagnostics,
    /// Heading ids, for the links that point at them.
    ids: HashSet<String>,
    locator: Locator<'a>,
    /// A chapter titled 目次 exists.
    toc_heading: bool,
    extra_h1: bool,
    /// Level of every heading counted from the chapter (1), for the Typst `toc` flag.
    heading_levels: Vec<u8>,
}

/// The IDs of all headings, which `#id` links can point at.
pub(crate) fn heading_ids(doc: &Document) -> HashSet<String> {
    let mut ids = HashSet::new();
    query_blocks(&doc.blocks, |b| {
        if let Block::Header(h) = b {
            ids.insert(h.1.id.to_string());
        }
    });
    ids
}

pub(crate) fn render(
    doc: &Document,
    fmt: Format,
    opts: &RenderOptions,
    outs: &[FenceOutput],
) -> Body {
    let mut cx = Ctx {
        fmt,
        opts,
        doc,
        outs,
        diags: Diagnostics::new(),
        ids: heading_ids(doc),
        locator: Locator::new(&doc.text, &doc.map),
        toc_heading: false,
        extra_h1: false,
        heading_levels: Vec::new(),
    };

    let mut blocks = doc.blocks.clone();
    if !title::take_title(&mut blocks) {
        cx.diags.push(Diagnostic::new(
            codes::E_DOC_TITLE_MISSING,
            "the document has no H1",
        ));
    }
    if outs.len() != doc.fences.len() {
        cx.diags.push(Diagnostic::new(
            codes::E_DSL_RENDER,
            format!(
                "fence output count mismatch: {} outputs for {} fences",
                outs.len(),
                doc.fences.len()
            ),
        ));
    }
    let mut blocks = cx.blocks(blocks, true);

    let toc = match fmt {
        Format::Html => number::finish_html(&mut blocks, opts, cx.toc_heading),
        Format::Typst => cx.typst_has_toc(),
    };
    let text = match emit::write(fmt, blocks) {
        Ok(t) if t.is_empty() => t,
        Ok(t) => t + "\n",
        Err(e) => {
            cx.diags.push(Diagnostic::new(
                codes::E_DOC_PARSE,
                format!("cannot write the body: {e}"),
            ));
            String::new()
        }
    };
    Body {
        text,
        toc,
        diagnostics: cx.diags,
    }
}

impl Ctx<'_> {
    /// Transforms a list of blocks. `top` is true for the blocks of the document itself.
    pub(super) fn blocks(&mut self, blocks: Vec<Block>, top: bool) -> Vec<Block> {
        let mut out = Vec::with_capacity(blocks.len());
        let mut directive: Option<table::Directive> = None;
        for b in blocks {
            let pending = directive.take();
            let (b, place) = located::take(b);
            let first = out.len();
            match b {
                Block::RawBlock(raw) if raw.0.0 == "html" => {
                    let text = raw.1.trim();
                    if text == crate::document::PAGE_BREAK {
                        out.push(self.page_break(top));
                    } else if let Some(d) = self.table_directive(text) {
                        directive = Some(match pending {
                            Some(p) => p.merge(d),
                            None => d,
                        });
                    } else {
                        out.extend(self.html_block(text, pending));
                    }
                }
                other => out.extend(self.block(other, top, pending)),
            }
            if let Some(place) = place
                && self.fmt == Format::Html
            {
                let written = out.split_off(first);
                out.extend(written.into_iter().map(|b| located::put(b, &place)));
            }
        }
        out
    }

    fn block(&mut self, b: Block, top: bool, directive: Option<table::Directive>) -> Vec<Block> {
        match b {
            Block::Header(h) => vec![self.heading(*h)],
            Block::Para(inl) => {
                if top && let [Inline::Image(_)] = inl.as_slice() {
                    let Some(Inline::Image(image)) = inl.into_iter().next() else {
                        unreachable!("the slice pattern matched one image");
                    };
                    return vec![self.markdown_figure(*image)];
                }
                vec![Block::Para(self.inlines(inl))]
            }
            Block::Plain(inl) => vec![Block::Plain(self.inlines(inl))],
            Block::LineBlock(lines) => vec![Block::LineBlock(
                lines.into_iter().map(|l| self.inlines(l)).collect(),
            )],
            Block::BlockQuote(bs) => match self.alert(&bs) {
                Some(alert) => vec![alert],
                None => vec![Block::BlockQuote(self.blocks(bs, false))],
            },
            Block::BulletList(items) => vec![Block::BulletList(
                items.into_iter().map(|i| self.blocks(i, false)).collect(),
            )],
            Block::OrderedList(b) => {
                let (attr, items) = *b;
                vec![Block::ordered_list(
                    attr,
                    items.into_iter().map(|i| self.blocks(i, false)).collect(),
                )]
            }
            Block::CodeBlock(c) => self.code_block(*c, directive),
            Block::Table(t) => self.table(*t, directive),
            Block::Div(d) => {
                let (attr, bs) = *d;
                vec![Block::div(attr, self.blocks(bs, false))]
            }
            Block::HorizontalRule => vec![self.horizontal_rule()],
            other => vec![other],
        }
    }

    /// Adds a diagnostic. The position is found by searching for `needle`.
    pub(super) fn report(&mut self, code: &'static str, message: String, needle: Option<&str>) {
        let mut d = Diagnostic::new(code, message);
        if let Some(span) = needle.and_then(|n| self.locator.find(n)) {
            d = d.with_span(span);
        }
        self.diags.push(d);
    }

    /// Writes blocks with the writer of the output format.
    pub(super) fn write_fragment(&mut self, blocks: Vec<Block>) -> String {
        emit::write(self.fmt, blocks).unwrap_or_else(|e| {
            self.report(
                codes::E_DOC_PARSE,
                format!("cannot write the body: {e}"),
                None,
            );
            String::new()
        })
    }

    /// Plain text with white space folded to single spaces.
    pub(crate) fn plain(inlines: &[Inline]) -> String {
        stringify(inlines)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An attribute set that only carries classes.
pub(super) fn classes(names: &[&str]) -> Attr {
    Attr::new("", names.iter().map(|n| (*n).into()).collect(), vec![])
}

// 52 end-to-end render tests; each parses Markdown through weavon, which takes minutes per
// test under Miri (about 160 CPU-minutes for the module). The pure unit tests of the other
// modules still run under Miri.
#[cfg(test)]
#[cfg(not(miri))]
mod tests;
