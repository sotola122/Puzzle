//! Renderer diagnostics.
//!
//! A renderer reports problems with the code of its TypeScript original
//! (`PKT_E304`, `BM_E_ROUTE_WIREGYPH`, `IF_E_SVG_MULTI_OP`, ...) so that users
//! and goldens see the same names. `Diagnostic::code` is `&'static str`, so
//! each renderer crate declares its codes as `pub const` strings in a `codes`
//! module and builds diagnostics from those constants; a code that is not a
//! constant does not compile. Failures that have no code in the original
//! (`code: null` in the goldens, an internal error) use `E_DSL_RENDER`.
//!
//! Positions are relative to the description: line and column 1-based inside
//! the fence source, in a [`Span`] whose `file` is empty. [`rebase`] moves
//! them into the Markdown file.

use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, Severity, Span, codes};

/// `Warning` for `W_*` codes and the library codes with a `_W_` part
/// (`IF_W_VALIDATE`), `Error` otherwise.
pub fn severity_of(code: &str) -> Severity {
    if code.starts_with("W_") || code.contains("_W_") || is_numbered_warning(code) {
        Severity::Warning
    } else {
        Severity::Error
    }
}

/// Wireglyph numbers its packet codes `PKT_E<nnn>` and `PKT_W<nnn>`.
fn is_numbered_warning(code: &str) -> bool {
    code.split_once("_W")
        .is_some_and(|(_, rest)| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// A diagnostic with the severity implied by its code and no position.
pub fn diagnostic(code: &'static str, message: impl Into<String>) -> Diagnostic {
    let mut d = Diagnostic::new(code, message);
    d.severity = severity_of(code);
    d
}

/// A diagnostic at `line` and `column` (1-based) of the description.
/// A `column` of 0 means "unknown" and is stored as 1.
pub fn diagnostic_at(
    code: &'static str,
    message: impl Into<String>,
    line: u32,
    column: u32,
) -> Diagnostic {
    diagnostic(code, message).with_span(Span {
        file: PathBuf::new(),
        line: line.max(1),
        column: column.max(1),
    })
}

/// `E_DSL_RENDER`: a failure without a code of its own.
pub fn render_failure(message: impl Into<String>) -> Diagnostic {
    diagnostic(codes::E_DSL_RENDER, message)
}

/// True if the span is relative to its description (empty file).
pub fn is_relative(span: &Span) -> bool {
    span.file.as_os_str().is_empty()
}

/// Moves relative spans into the Markdown file. `origin` is the position of
/// the first source line of the description: line `n` of the description
/// becomes `origin.line + n - 1` in `origin.file`, the column is kept.
/// Diagnostics without a span get `origin` itself.
pub fn rebase(diagnostics: Diagnostics, origin: &Span) -> Diagnostics {
    diagnostics
        .into_iter()
        .map(|mut d| {
            d.span = Some(match d.span.take() {
                Some(span) if is_relative(&span) => Span {
                    file: origin.file.clone(),
                    line: origin.line + span.line.saturating_sub(1),
                    column: span.column,
                },
                Some(span) => span,
                None => origin.clone(),
            });
            d
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_follows_the_code() {
        for code in ["W_DSL_UNAVAILABLE", "IF_W_VALIDATE", "PKT_W101"] {
            assert_eq!(severity_of(code), Severity::Warning, "{code}");
        }
        for code in [
            "E_DSL_RENDER",
            "PKT_E304",
            "BM_E_ROUTE_WIREGYPH",
            "IF_E_PARSE",
            "PKT_E_COLOR",
            "WG_E_MEMORY_RANGE",
        ] {
            assert_eq!(severity_of(code), Severity::Error, "{code}");
        }
    }

    #[test]
    fn builders_set_severity_and_relative_spans() {
        let d = diagnostic("IF_W_VALIDATE", "x");
        assert_eq!(d.severity, Severity::Warning);
        assert!(d.span.is_none());
        let d = diagnostic_at("PKT_E304", "gap", 8, 0);
        let span = d.span.unwrap();
        assert!(is_relative(&span));
        assert_eq!((span.line, span.column), (8, 1));
        assert_eq!(render_failure("boom").code, "E_DSL_RENDER");
    }

    #[test]
    fn rebase_moves_relative_spans_and_fills_missing_ones() {
        let origin = Span {
            file: PathBuf::from("docs/src/a.md"),
            line: 40,
            column: 1,
        };
        let diagnostics: Diagnostics = [
            diagnostic_at("PKT_E304", "gap", 8, 5),
            diagnostic("BM_E_NONFINITE_GEOMETRY", "nan"),
            diagnostic("X_E_ABSOLUTE", "kept").with_span(Span {
                file: PathBuf::from("other.md"),
                line: 3,
                column: 2,
            }),
        ]
        .into_iter()
        .collect();
        let out: Vec<_> = rebase(diagnostics, &origin).into_iter().collect();
        let spans: Vec<_> = out.iter().map(|d| d.span.clone().unwrap()).collect();
        assert_eq!(
            (spans[0].file.clone(), spans[0].line, spans[0].column),
            (PathBuf::from("docs/src/a.md"), 47, 5)
        );
        assert_eq!(spans[1], origin);
        assert_eq!(
            (spans[2].file.clone(), spans[2].line),
            (PathBuf::from("other.md"), 3)
        );
    }
}
