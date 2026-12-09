//! `SourceDiagnostic` to `Diagnostic`.

use puzzle_diag::{Diagnostic, Span, codes};
use typst::World;
use typst::WorldExt;
use typst::diag::{Severity, SourceDiagnostic};

use crate::world::PuzzleWorld;

pub(crate) fn convert(world: &PuzzleWorld, d: &SourceDiagnostic) -> Diagnostic {
    let code = match d.severity {
        Severity::Error => codes::E_PDF_COMPILE,
        Severity::Warning => codes::W_PDF_COMPILE,
    };
    let mut out = Diagnostic::new(code, d.message.to_string());
    if !d.hints.is_empty() {
        out = out.with_hint(
            d.hints
                .iter()
                .map(|h| h.v.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        );
    }
    if let Some(span) = position(world, d) {
        out = out.with_span(span);
    }
    out
}

fn position(world: &PuzzleWorld, d: &SourceDiagnostic) -> Option<Span> {
    let id = d.span.id()?;
    let source = world.source(id).ok()?;
    let range = world.range(d.span)?;
    let lines = source.lines();
    let line = lines.byte_to_line(range.start)?;
    let column = lines.byte_to_column(range.start)?;
    Some(Span {
        file: world.display_path(id),
        line: u32::try_from(line + 1).ok()?,
        column: u32::try_from(column + 1).ok()?,
    })
}
