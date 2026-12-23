//! Assembling, Markdown parsing, AST transforms and Typst/HTML body output.
//!
//! weavon is used inside this crate only; no weavon type is part of the API.
//!
//! The steps are [`assemble`] (include expansion and image paths), [`parse`]
//! (front matter, AST, fences) and [`Document::render`] (transforms and writer).

mod assemble;
mod document;
mod emit;
mod front_matter;
mod located;
mod read;
mod render;
mod scan;

pub use assemble::{
    Assembled, ElementLine, Expand, Expansion, IncludeLine, Redraw, Source, assemble,
    assemble_redrawn, assemble_text, include_lines,
};
pub use document::{
    Body, Break, BrokenLink, Document, Fence, FenceOutput, Format, Image, Numbering, Outline,
    OutlineHeading, Page, RenderOptions, Tables, Toc, parse, parse_located,
};
pub use front_matter::{Meta, Revision};

/// Compiles a regex literal. The literals are constants exercised by the tests,
/// so a failure here is a programming error, not an input error.
#[allow(
    clippy::expect_used,
    reason = "regex literals are compile-time constants checked by the test suite"
)]
pub(crate) fn static_regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("invalid regex literal")
}
