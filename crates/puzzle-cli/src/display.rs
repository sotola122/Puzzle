//! How diagnostics and colours are shown.

use std::fmt::Write as _;
use std::path::Path;

use puzzle_diag::{Diagnostic, Severity, slash_path};

use crate::args::ColorArg;

/// `--color auto` colours only a terminal, and never when `NO_COLOR` is set
/// to a non-empty value.
pub fn use_color(choice: ColorArg, no_color: bool, is_terminal: bool) -> bool {
    match choice {
        ColorArg::Always => true,
        ColorArg::Never => false,
        ColorArg::Auto => is_terminal && !no_color,
    }
}

/// A path as shown to the user: relative to `base` when it lies below it, and
/// a relative path as it is, both written with `/` on every OS. An absolute
/// path outside `base` is shown in the platform's form.
pub fn display_path(path: &Path, base: &Path) -> String {
    match path.strip_prefix(base) {
        Ok(relative) => slash_path(relative),
        Err(_) if path.is_relative() => slash_path(path),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

/// `file:line:column [CODE] message`, then the hint on a second line. The
/// position prefix is left out when the diagnostic has none.
pub fn format_diagnostic(d: &Diagnostic, base: &Path, color: bool) -> String {
    let (on, off) = if color {
        let code = match d.severity {
            Severity::Error => "\x1b[1;31m",
            Severity::Warning => "\x1b[1;33m",
        };
        (code, "\x1b[0m")
    } else {
        ("", "")
    };

    let mut out = String::new();
    if let Some(span) = &d.span {
        let _ = write!(
            out,
            "{}:{}:{} ",
            display_path(&span.file, base),
            span.line,
            span.column
        );
    }
    let _ = write!(out, "{on}[{}]{off} {}", d.code, d.message);
    if let Some(hint) = &d.hint {
        let _ = write!(out, "\n  hint: {hint}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_diag::{Span, codes};
    use std::path::PathBuf;

    fn error() -> Diagnostic {
        Diagnostic::new(codes::E_DOC_INCLUDE_NOT_FOUND, "include not found: a.md")
    }

    #[test]
    fn position_prefix_only_when_known() {
        let base = Path::new("/w");
        assert_eq!(
            format_diagnostic(&error(), base, false),
            "[E_DOC_INCLUDE_NOT_FOUND] include not found: a.md"
        );
        let with_span = error().with_span(Span {
            file: PathBuf::from("/w/docs/src/index.md"),
            line: 10,
            column: 1,
        });
        assert_eq!(
            format_diagnostic(&with_span, base, false),
            "docs/src/index.md:10:1 [E_DOC_INCLUDE_NOT_FOUND] include not found: a.md"
        );
    }

    #[test]
    fn paths_outside_the_base_stay_absolute() {
        let d = error().with_span(Span {
            file: PathBuf::from("/elsewhere/x.md"),
            line: 2,
            column: 3,
        });
        assert!(format_diagnostic(&d, Path::new("/w"), false).starts_with("/elsewhere/x.md:2:3 "));
    }

    #[test]
    fn hint_goes_on_its_own_line() {
        let d = error().with_hint("create the file");
        assert_eq!(
            format_diagnostic(&d, Path::new("/w"), false),
            "[E_DOC_INCLUDE_NOT_FOUND] include not found: a.md\n  hint: create the file"
        );
    }

    #[test]
    fn colour_marks_only_the_code_and_depends_on_severity() {
        let e = format_diagnostic(&error(), Path::new("/w"), true);
        assert!(e.contains("\x1b[1;31m[E_DOC_INCLUDE_NOT_FOUND]\x1b[0m"));
        let w = Diagnostic::new(codes::W_DSL_UNAVAILABLE, "x");
        assert!(
            format_diagnostic(&w, Path::new("/w"), true).contains("\x1b[1;33m[W_DSL_UNAVAILABLE]")
        );
    }

    #[test]
    fn color_choice() {
        use ColorArg::*;
        assert!(use_color(Always, true, false));
        assert!(!use_color(Never, false, true));
        assert!(use_color(Auto, false, true));
        assert!(!use_color(Auto, true, true));
        assert!(!use_color(Auto, false, false));
    }
}
