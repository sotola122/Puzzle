//! `dipsw` fences.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct Dipsw;

impl KindRenderer for Dipsw {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_wireglyph::render_dipsw(request)
    }
}
