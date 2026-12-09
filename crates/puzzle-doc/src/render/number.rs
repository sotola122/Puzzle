//! The HTML-only finish: section numbers, figure numbers, the table of contents.

use weavon_ast::walk::walk_inlines_mut;
use weavon_ast::{Attr, Block, Inline};
use weavon_core::shared::stringify;

use super::figure::FIG_NUM;
use crate::document::Format;
use crate::document::RenderOptions;
use crate::emit::{self, html::TocEntry, raw_block};

struct Numberer<'a> {
    opts: &'a RenderOptions,
    /// Counters for chapter (index 1) down to level 6.
    sections: [u32; 7],
    figure: u32,
    toc: Vec<TocEntry>,
}

/// Numbers sections and figures and puts the table of contents first.
/// Returns whether the document got a table of contents.
pub(super) fn finish_html(
    blocks: &mut Vec<Block>,
    opts: &RenderOptions,
    has_toc_heading: bool,
) -> bool {
    let mut n = Numberer {
        opts,
        sections: [0; 7],
        figure: 0,
        toc: Vec::new(),
    };
    n.walk(blocks);
    let wanted = opts.toc.enabled && !has_toc_heading && !n.toc.is_empty();
    if wanted {
        blocks.insert(0, raw_block(Format::Html, emit::html::toc(&n.toc)));
    }
    wanted
}

impl Numberer<'_> {
    fn walk(&mut self, blocks: &mut [Block]) {
        for b in blocks {
            match b {
                Block::Header(h) => {
                    let (level, attr, inlines) = &mut **h;
                    self.heading(*level, attr, inlines);
                }
                Block::Figure(f) => {
                    self.figure += 1;
                    let label = format!("図 {}-{}", self.sections[1], self.figure);
                    walk_inlines_mut(&mut f.1.long, |i| {
                        if let Inline::Span(s) = i
                            && s.0.has_class(FIG_NUM)
                        {
                            s.1 = vec![Inline::Str(label.as_str().into())];
                        }
                    });
                }
                Block::BlockQuote(x) => self.walk(x),
                Block::Div(d) => self.walk(&mut d.1),
                Block::BulletList(items) => items.iter_mut().for_each(|i| self.walk(i)),
                Block::OrderedList(o) => o.1.iter_mut().for_each(|i| self.walk(i)),
                _ => {}
            }
        }
    }

    /// `level` is 2 for a chapter in HTML.
    fn heading(&mut self, level: i64, attr: &Attr, inlines: &mut Vec<Inline>) {
        let rel = (level - 1).clamp(1, 6) as usize;
        if rel == 1 {
            self.figure = 0;
        }
        if self.opts.numbering.enabled && rel <= usize::from(self.opts.numbering.depth) {
            self.sections[rel] += 1;
            self.sections[rel + 1..].fill(0);
            let label = self.sections[1..=rel]
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(".");
            inlines.insert(0, Inline::Space);
            inlines.insert(
                0,
                Inline::span(
                    super::classes(&["sec-num"]),
                    vec![Inline::Str(label.into())],
                ),
            );
        }
        if rel <= usize::from(self.opts.toc.depth) {
            self.toc.push(TocEntry {
                level: rel as u8,
                id: attr.id.to_string(),
                label: stringify(inlines).to_string(),
            });
        }
    }
}
