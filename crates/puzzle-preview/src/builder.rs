//! The build the preview repeats, behind a trait so that tests can run the
//! whole loop without Typst.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use puzzle_build::{BuildOptions, BuildReport, Formats, Silent};
use puzzle_config::{Target, Workspace};
use puzzle_diag::Diagnostics;

/// What one build left behind.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// The PDF, when this build wrote one.
    pub pdf: Option<PathBuf>,
    /// The HTML, when this build wrote one.
    pub html: Option<PathBuf>,
    /// The files the build read (what to watch).
    pub inputs: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
}

impl Outcome {
    pub fn failed(diagnostics: Diagnostics) -> Self {
        Self {
            diagnostics,
            ..Self::default()
        }
    }

    pub fn ok(&self) -> bool {
        !self.diagnostics.has_errors()
    }
}

/// Builds one target. Called on a blocking thread.
pub(crate) trait Builder: Send + Sync + 'static {
    fn build(&self, workspace: &Workspace, target: &Target) -> Outcome;
}

/// The real build, through `puzzle-build`.
pub(crate) struct PuzzleBuilder;

/// File times are read from a coarse clock that can run a few milliseconds
/// behind `SystemTime::now`.
const CLOCK_SLACK: Duration = Duration::from_millis(100);

impl Builder for PuzzleBuilder {
    fn build(&self, workspace: &Workspace, target: &Target) -> Outcome {
        let started = SystemTime::now();
        let BuildReport {
            targets,
            diagnostics,
        } = puzzle_build::build(
            workspace,
            std::slice::from_ref(&target.id),
            Formats::default(),
            &BuildOptions::default(),
            &Silent,
        );
        let mut outcome = Outcome::failed(diagnostics);
        if let Some(report) = targets.into_iter().next() {
            outcome.pdf = report.pdf;
            outcome.inputs = report.inputs;
            outcome.diagnostics.extend(report.diagnostics);
        }
        // An HTML file from an earlier `puzzle build` is not this build's
        // output; serving it would show a page that does not match the PDF.
        if outcome.ok() && written_since(&target.html, started) {
            outcome.html = Some(target.html.clone());
        }
        outcome
    }
}

fn written_since(path: &Path, started: SystemTime) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|modified| modified + CLOCK_SLACK >= started)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn only_a_file_written_since_the_build_started_counts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.html");
        assert!(!written_since(&path, SystemTime::now()));

        File::create(&path).unwrap();
        let now = SystemTime::now();
        assert!(written_since(&path, now));

        let old = now - Duration::from_secs(60);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(!written_since(&path, now));
    }
}
