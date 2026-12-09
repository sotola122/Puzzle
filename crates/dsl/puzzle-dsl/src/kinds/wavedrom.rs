//! `WaveDrom` JSON files (JSON5).

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use super::KindRenderer;

pub(super) struct WaveDrom;

impl KindRenderer for WaveDrom {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        puzzle_dsl_wavedrom::render(request)
    }
}
