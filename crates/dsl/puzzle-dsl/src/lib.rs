//! Entry point of the DSL renderers: fence classification, dispatch to the
//! renderer crates and the shared result types.
//!
//! `classify` decides what a fence is, `references` names the files a
//! description reads, `render` draws it. The renderer crates are pure
//! (no file, clock or environment access); the caller reads the files and
//! passes their contents in [`Input::files`].

mod classify;
mod kinds;
mod render;

pub use classify::{Classified, Kind, classify};
pub use puzzle_dsl_core::{
    Color, Fonts, Options, Output, PacketFontSizes, PacketOptions, PacketWidth, Palette, Rendered,
    Status, Svg, Want, rebase,
};
pub use render::{
    Input, RENDERER_VERSION, html_stylesheet, references, render, render_with_warnings,
};
