// Ported from sotola122/Tessaline src/model-normalized.ts (`RenderOptions`) and
// src/index.ts (`InterfaceRenderOptions`) (MIT, Copyright sotola122)
//
//! Options of the library-level renderers.

use crate::html_shared::Chrome;
use crate::model::Include;
use crate::normalize::Filter;
use crate::svg::SvgStyle;

/// `InterfaceRenderOptions` plus Puzzle's additions. `Default` is the
/// library's behaviour, which the goldens record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderOptions {
    /// Prefix of the anchor ids (`href="#<prefix>if-op-..."`).
    pub id_prefix: String,
    /// Render only the operation with this id.
    pub operation: Option<String>,
    pub include_operations: Option<Vec<String>>,
    pub include: Include,
    /// Echoed in the result's `source_paths`.
    pub source_path: Option<String>,
    /// Puzzle: the ids of the tables to draw, in drawing order (see
    /// [`crate::tables`]); every table when `None`.
    pub tables: Option<Vec<String>>,
    /// Puzzle: whether the spec header, table headings and captions are drawn.
    pub chrome: Chrome,
    /// The SVG's page width, wrapping, colours and font.
    pub svg: SvgStyle,
}

impl RenderOptions {
    pub(crate) fn filter(&self) -> Filter {
        Filter {
            operation: self.operation.clone(),
            include_operations: self.include_operations.clone(),
            include: self.include.clone(),
        }
    }
}
