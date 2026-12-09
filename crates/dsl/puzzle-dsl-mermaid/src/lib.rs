//! Port of beautiful-mermaid: Mermaid flowcharts, state, sequence, class, ER, XY chart and
//! swimlane diagrams to SVG, without a browser. Every diagram type of the original is ported
//! except its ASCII output.
//!
//! Layout of the graph-based diagrams goes through `puzzle-dsl-elk`. Colours are resolved to
//! `#rrggbb` when drawing; the CSS custom properties and `color-mix()` of the original are
//! not written.

#[macro_use]
mod macros;

pub mod class;
pub mod codes;
pub mod detect;
mod emoji;
pub mod er;
pub mod geometry;
pub mod graph;
mod options;
mod render;
pub mod sequence;
pub mod swimlane;
pub mod text;
pub mod theme;
pub mod xychart;

pub use options::{MermaidOptions, RenderStyle};
pub use render::{decode_xml, render, render_svg};
