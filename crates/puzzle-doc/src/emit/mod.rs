//! Calls into the weavon writers and the strings that are written by hand.

pub(crate) mod html;
pub(crate) mod typst;

use std::sync::LazyLock;

use weavon_ast::{Block, Inline, Pandoc};
use weavon_core::{Context, Text, WrapOption, Writer, WriterOptions};

use crate::document::Format;

#[allow(
    clippy::expect_used,
    reason = "invariant: weavon-typst provides the typst writer"
)]
static TYPST: LazyLock<Writer> = LazyLock::new(|| {
    weavon_typst::writer("typst").expect("weavon-typst provides the typst writer")
});
#[allow(
    clippy::expect_used,
    reason = "invariant: weavon-html provides the html writer"
)]
static HTML: LazyLock<Writer> =
    LazyLock::new(|| weavon_html::writer("html").expect("weavon-html provides the html writer"));

/// Writes blocks as a fragment: no template, paragraphs on one line.
#[allow(clippy::expect_used, reason = "invariant: text writers give UTF-8")]
pub(crate) fn write(format: Format, blocks: Vec<Block>) -> Result<String, weavon_core::Error> {
    let writer = match format {
        Format::Typst => &*TYPST,
        Format::Html => &*HTML,
    };
    let mut options = WriterOptions::default();
    options.wrap_text = WrapOption::WrapNone;
    let doc = Pandoc {
        meta: weavon_ast::Meta::default(),
        blocks,
    };
    let out = writer.write(&doc, &options, &mut Context::pure())?;
    let text = String::from_utf8(out.into_bytes()).expect("text writers give UTF-8");
    Ok(text.trim_end().to_string())
}

fn raw_format(format: Format) -> weavon_ast::Format {
    weavon_ast::Format::new(match format {
        Format::Typst => "typst",
        Format::Html => "html",
    })
}

/// A block that the writer of `format` copies as it is.
pub(crate) fn raw_block(format: Format, text: impl Into<Text>) -> Block {
    Block::raw_block(raw_format(format), text.into())
}

/// An inline that the writer of `format` copies as it is.
pub(crate) fn raw_inline(format: Format, text: impl Into<Text>) -> Inline {
    Inline::raw_inline(raw_format(format), text.into())
}
