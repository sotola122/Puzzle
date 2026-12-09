//! Rasterising one page for the visual tests of the basic design's 12th section.

use std::path::Path;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use puzzle_diag::{Diagnostic, Diagnostics, codes};

/// Renders page `page` (1-based) of `pdf` at `dpi` and returns PNG bytes.
///
/// 72 dpi matches the PDF's own coordinates (1 pt = 1/72 inch); the background is white.
/// This is not part of [`crate::verify`]; the visual tests use it to compare a page against an
/// approved image.
pub fn render_page_png(pdf: &Path, page: usize, dpi: f64) -> Result<Vec<u8>, Diagnostics> {
    let failure =
        |message: String| Diagnostics::from(Diagnostic::new(codes::E_VERIFY_FAILURE, message));

    if !(dpi.is_finite() && dpi > 0.0) {
        return Err(failure(format!("dpi must be a positive number, got {dpi}")));
    }

    let data = std::fs::read(pdf)
        .map_err(|error| failure(format!("cannot read {}: {error}", pdf.display())))?;
    let document = Pdf::new(data)
        .map_err(|error| failure(format!("cannot read {}: {error:?}", pdf.display())))?;

    let pages = document.pages();
    if pages.is_empty() {
        return Err(failure("the PDF has no pages".to_owned()));
    }
    if page == 0 || page > pages.len() {
        return Err(failure(format!(
            "page {page} is out of range (1..={})",
            pages.len()
        )));
    }

    let scale = (dpi / 72.0) as f32;
    let cache = RenderCache::new();
    let pixmap = hayro::render(
        &pages[page - 1],
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );

    pixmap
        .into_png()
        .map_err(|error| failure(format!("cannot encode the page as PNG: {error}")))
}
