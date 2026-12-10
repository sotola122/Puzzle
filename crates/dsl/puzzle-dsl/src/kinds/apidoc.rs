//! `apidoc` fences: interface-spec tables drawn by Tessaline.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Fonts, Palette, Rendered, Request};

use super::KindRenderer;

pub(super) struct ApiDoc;

impl KindRenderer for ApiDoc {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_tessaline::render(request)
    }

    fn references(&self, source: &str) -> Vec<String> {
        puzzle_dsl_tessaline::references(source)
    }
}

/// The CSS of the HTML fragments, with colours from `palette` and the font lists.
pub(crate) fn stylesheet(palette: &Palette, fonts: &Fonts) -> String {
    puzzle_dsl_tessaline::stylesheet(palette, fonts)
}
