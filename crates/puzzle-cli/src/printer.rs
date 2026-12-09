//! Where output goes: diagnostics to stderr, results to stdout.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use puzzle_diag::{Diagnostic, Diagnostics, Severity, codes};

use crate::display;

/// Exit codes: success is 0, then failure, then wrong usage.
pub const EXIT_FAILURE: u8 = 1;
pub const EXIT_USAGE: u8 = 2;

/// Writes diagnostics and results.
pub struct Printer {
    /// Paths are shown relative to this directory.
    pub base: PathBuf,
    /// Colour on stderr, where diagnostics go.
    pub color_err: bool,
    /// Colour on stdout, where results go.
    pub color_out: bool,
    pub quiet: bool,
}

impl Printer {
    /// Diagnostics go to stderr; warnings are dropped under `--quiet`.
    pub fn diagnostics(&self, diagnostics: &Diagnostics) {
        for d in diagnostics {
            self.diagnostic(d);
        }
    }

    pub fn diagnostic(&self, d: &Diagnostic) {
        if self.quiet && d.severity == Severity::Warning {
            return;
        }
        eprintln!(
            "{}",
            display::format_diagnostic(d, &self.base, self.color_err)
        );
    }

    /// A line of results on stdout; nothing under `--quiet`.
    pub fn info(&self, line: impl Display) {
        if !self.quiet {
            println!("{line}");
        }
    }

    /// A path as shown to the user.
    pub fn path(&self, path: &Path) -> String {
        display::display_path(path, &self.base)
    }

    /// Shows the diagnostics of a failed command and picks its exit code: 2
    /// when one of them is a usage error, otherwise 1.
    pub fn fail(&self, diagnostics: &Diagnostics) -> ExitCode {
        self.diagnostics(diagnostics);
        exit_code(diagnostics)
    }
}

/// The exit code of a failure: 2 for a usage error, otherwise 1.
pub fn exit_code(diagnostics: &Diagnostics) -> ExitCode {
    if diagnostics.iter().any(|d| d.code == codes::E_USAGE) {
        ExitCode::from(EXIT_USAGE)
    } else {
        ExitCode::from(EXIT_FAILURE)
    }
}
