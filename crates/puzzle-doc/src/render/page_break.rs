//! Transform 2: page breaks and horizontal rules.

use weavon_ast::Block;

use super::Ctx;
use crate::document::Format;
use crate::emit::raw_block;

impl Ctx<'_> {
    /// A page-break marker. Outside the top level it was a thematic break.
    pub(super) fn page_break(&self, top: bool) -> Block {
        if !top {
            return self.horizontal_rule();
        }
        match self.fmt {
            Format::Typst => raw_block(Format::Typst, "#pagebreak()"),
            Format::Html => raw_block(Format::Html, "<div class=\"page-break\"></div>"),
        }
    }

    /// weavon-typst would write `#divider()`, which the template does not have.
    pub(super) fn horizontal_rule(&self) -> Block {
        match self.fmt {
            Format::Typst => raw_block(Format::Typst, "#line(length: 100%)"),
            Format::Html => Block::HorizontalRule,
        }
    }
}
