//! Shared pieces of the DSL renderers: SVG writer, colours and palette,
//! JavaScript-compatible number formatting, text width tables, the types
//! renderers and `puzzle-dsl` exchange, and renderer diagnostics.
//!
//! Every renderer crate (`puzzle-dsl-wireglyph`, `-mermaid`, `-tessaline`,
//! `-wavedrom`) depends on this crate and on nothing of `puzzle-dsl`.

pub mod color;
pub mod diag;
pub mod measure;
pub mod num;
pub mod palette;
pub mod types;
pub mod writer;
pub mod xml;

pub use color::Color;
pub use diag::{diagnostic, diagnostic_at, is_relative, rebase, render_failure, severity_of};
pub use measure::{Run, RunTable, RunTableError, TextMeasurer};
pub use num::{js_number, js_round, round_to, round_to_fixed, to_fixed};
pub use palette::{
    MermaidColors, PacketColors, Palette, Status, TRANSPORT_CHIPS, TessalineColors, Tone,
    WaveDromColors,
};
pub use types::{
    Fonts, Options, Output, PacketFontSizes, PacketOptions, PacketWidth, Rendered, Request, Svg,
    Want,
};
pub use writer::{AttrValue, Attrs, SvgWriter};
pub use xml::{css_font_stack, escape_xml, escape_xml_apos, svg_id, svg_root_size};

/// Compiles a regex literal. The literals are constants exercised by the tests,
/// so a failure here is a programming error, not an input error.
#[allow(
    clippy::expect_used,
    reason = "regex literals are compile-time constants checked by the test suite"
)]
pub fn static_regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("invalid regex literal")
}
