//! `packet` fences, and packet sources inside `mermaid` fences (one SVG per page).

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct Packet;

impl KindRenderer for Packet {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_wireglyph::render_packet(request)
    }
}
