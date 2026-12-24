//! What `lint` returns.

use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, Severity, codes};

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The rule ID as textlint prints it: `ja-spacing/ja-space-after-question`,
    /// `prh`, `validate-section-refs`.
    pub rule: String,
    /// Only errors fail the lint.
    pub severity: Severity,
    pub message: String,
    /// 1-based.
    pub line: u32,
    /// 1-based, counted in UTF-16 units like textlint.
    pub column: u32,
    /// Whether `--fix` can repair it.
    pub fixable: bool,
}

/// The result for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReport {
    pub path: PathBuf,
    /// The findings left. With `fix` they are the ones in the fixed text.
    pub messages: Vec<Message>,
    /// With `fix` and a change: the repaired text. The caller writes it.
    pub fixed: Option<String>,
    /// With `fix`: the findings that were repaired, at their place in the
    /// text before their rule ran.
    pub applied: Vec<Message>,
}

impl FileReport {
    fn error_count(&self) -> usize {
        self.messages
            .iter()
            .filter(|m| m.severity == Severity::Error)
            .count()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintReport {
    pub files: Vec<FileReport>,
    /// Problems with the run itself: `W_LINT_RULE_UNAVAILABLE`,
    /// `E_LINT_DICTIONARY`, unreadable files.
    pub diagnostics: Diagnostics,
}

impl LintReport {
    /// The number of findings over all files.
    pub fn violation_count(&self) -> usize {
        self.files.iter().map(|f| f.messages.len()).sum()
    }

    /// The number of findings that are errors.
    pub fn error_count(&self) -> usize {
        self.files.iter().map(FileReport::error_count).sum()
    }

    /// The number of findings that are warnings.
    pub fn warning_count(&self) -> usize {
        self.violation_count() - self.error_count()
    }

    /// The number of repaired findings over all files.
    pub fn applied_count(&self) -> usize {
        self.files.iter().map(|f| f.applied.len()).sum()
    }

    /// `E_LINT_FAILURE` when there are errors.
    pub fn failure(&self) -> Option<Diagnostic> {
        let count = self.error_count();
        if count == 0 {
            return None;
        }
        let files = self.files.iter().filter(|f| f.error_count() > 0).count();
        Some(Diagnostic::new(
            codes::E_LINT_FAILURE,
            format!(
                "{count} lint problem{} in {files} file{}",
                if count == 1 { "" } else { "s" },
                if files == 1 { "" } else { "s" }
            ),
        ))
    }
}
