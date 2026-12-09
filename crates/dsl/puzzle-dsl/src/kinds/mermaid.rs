//! `mermaid` fences.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct Mermaid;

impl KindRenderer for Mermaid {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_mermaid::render(request)
    }
}
