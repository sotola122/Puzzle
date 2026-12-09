//! `registermap` and `register` fences.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct RegisterMap;

impl KindRenderer for RegisterMap {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_wireglyph::render_register_map(request)
    }
}
