//! `memorymap` and `memory-map` fences.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct MemoryMap;

impl KindRenderer for MemoryMap {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_wireglyph::render_memory_map(request)
    }
}
