//! What `format` and `unnumber` share: run a text transformation over files
//! and write, check or only list the ones that change.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use puzzle_diag::{Diagnostic, Severity};

use crate::files::{read_text, write_text};
use crate::printer::{EXIT_FAILURE, Printer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Write the changed files.
    Write,
    /// Write nothing; fail when a file would change.
    Check,
    /// Write nothing; list the files that would change.
    DryRun,
}

impl Mode {
    pub fn from_flags(check: bool, dry_run: bool) -> Self {
        if check {
            Mode::Check
        } else if dry_run {
            Mode::DryRun
        } else {
            Mode::Write
        }
    }
}

/// What the command is called in messages and which code its `--check`
/// failure has.
pub struct Wording {
    /// Past tense of the action: `formatted`.
    pub done: &'static str,
    /// What the check found: `formatting`.
    pub needs: &'static str,
    pub check_code: &'static str,
}

/// Applies `transform` to every file. A transformation that fails with a
/// warning skips the file; one that fails with an error fails the command
/// after the other files are done. Exit code 1 when a file could not be
/// processed, or in `Check` mode when one would change.
pub fn run(
    printer: &Printer,
    files: &[PathBuf],
    mode: Mode,
    wording: &Wording,
    mut transform: impl FnMut(&Path, &str) -> Result<String, Diagnostic>,
) -> ExitCode {
    let mut changed = 0usize;
    let mut failed = false;

    for path in files {
        let outcome = read_text(path)
            .and_then(|text| transform(path, &text).map(|out| (text, out)))
            .and_then(|(text, out)| {
                if out == text {
                    return Ok(false);
                }
                if mode == Mode::Write {
                    write_text(path, &out)?;
                }
                Ok(true)
            });
        match outcome {
            Ok(false) => {}
            Ok(true) => {
                changed += 1;
                let shown = printer.path(path);
                match mode {
                    Mode::Write => printer.info(format!("{} {shown}", wording.done)),
                    Mode::Check | Mode::DryRun => printer.info(format!("would change {shown}")),
                }
            }
            Err(d) => {
                failed |= d.severity == Severity::Error;
                printer.diagnostic(&d);
            }
        }
    }

    let count = files.len();
    printer.info(format!(
        "{count} file{}, {changed} {}",
        plural(count),
        match mode {
            Mode::Write => "changed",
            Mode::Check | Mode::DryRun => "would change",
        }
    ));

    if mode == Mode::Check && changed > 0 {
        printer.diagnostic(&Diagnostic::new(
            wording.check_code,
            format!(
                "{changed} file{} need{} {}",
                plural(changed),
                if changed == 1 { "s" } else { "" },
                wording.needs
            ),
        ));
        return ExitCode::from(EXIT_FAILURE);
    }
    if failed {
        ExitCode::from(EXIT_FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
