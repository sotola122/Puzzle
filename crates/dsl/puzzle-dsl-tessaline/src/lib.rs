// Ported from sotola122/Tessaline (MIT, Copyright sotola122)
//
//! Interface-spec tables: YAML or JSON specs (`apiVersion: interface-spec/v1`)
//! drawn as HTML or SVG tables. A 1:1 port of the TypeScript library
//! Tessaline, plus what Puzzle needs: table selection, no document title or
//! table headings, palette colours and a body-width SVG. See
//! `docs/design/puzzle/puzzle-dsl-tessaline.md`.
//!
//! Entry points:
//!
//! - [`render`] (with [`references`] and [`stylesheet`]) is what `puzzle-dsl`
//!   calls for an `apidoc` fence.
//! - [`render_interface_html`] and [`render_interface_svg`] are the library's
//!   own functions with its defaults; the goldens were compared against them.

mod api;
mod escape;
mod fence;
mod html;
mod html_shared;
mod html_tables;
mod model;
mod normalize;
mod normalize_bindings;
mod normalize_ble;
mod normalize_records;
mod normalize_schema;
mod options;
mod parser;
mod styles;
mod svg;
pub mod tables;
mod validate;
mod value;

pub use api::{
    Failure, HtmlResult, ParseResult, SvgRenderResult, parse_interface_spec, render_interface_html,
    render_interface_html_checked, render_interface_svg, render_interface_svg_checked,
};
pub use fence::{references, render};
pub use html::{HtmlDocument, render_spec_fragment, render_spec_html};
pub use html_shared::Chrome;
pub use model::{
    Include, KeyValueRow, NormalizedAddress, NormalizedErrorRow, NormalizedExample,
    NormalizedFieldRow, NormalizedFieldTable, NormalizedGenericColumn, NormalizedGenericTable,
    NormalizedOperation, NormalizedResponseRow, NormalizedSpec,
};
pub use normalize::{Filter, filter_operations, normalize_spec};
pub use options::RenderOptions;
pub use parser::{ParseError, parse_json_or_yaml_object, parse_spec};
pub use styles::{LIBRARY_STYLES, recolor, stylesheet};
pub use svg::{SvgResult, SvgStyle, Wrap, render_spec_svg};
pub use validate::{Issue, Severity, validate_spec};
pub use value::{Value, to_json};

/// Diagnostic codes. The first five are the library's own (`errors.ts`,
/// `index.ts`); `IF_E_UNKNOWN_TABLE` is Puzzle's.
pub mod codes {
    /// The spec is not readable YAML or JSON, or its root is not a mapping.
    pub const IF_E_PARSE: &str = "IF_E_PARSE";
    /// A validation error.
    pub const IF_E_VALIDATE: &str = "IF_E_VALIDATE";
    /// A validation warning.
    pub const IF_W_VALIDATE: &str = "IF_W_VALIDATE";
    /// No operation matched the filter.
    pub const IF_E_EMPTY_FILTER: &str = "IF_E_EMPTY_FILTER";
    /// SVG output was asked for more than one operation.
    pub const IF_E_SVG_MULTI_OP: &str = "IF_E_SVG_MULTI_OP";
    /// `include.tables` names a table that does not exist.
    pub const IF_E_UNKNOWN_TABLE: &str = "IF_E_UNKNOWN_TABLE";
}
