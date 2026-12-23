//! The build the preview repeats, behind a trait so that tests can run the
//! whole loop without Typst.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use puzzle_build::{BuildOptions, BuildReport, Formats, Silent};
use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_html::PageText;
use puzzle_review::Store;

/// What one build left behind.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// The PDF, when this build wrote one.
    pub pdf: Option<PathBuf>,
    /// The HTML, when this build wrote one.
    pub html: Option<PathBuf>,
    /// The page of the review, when this build made one.
    pub page: Option<Arc<ReviewPage>>,
    /// The files the build read (what to watch).
    pub inputs: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
}

/// The HTML of a review and the text comments point into. They are kept together: an offset
/// means nothing in the text of another build.
#[derive(Debug, Default)]
pub(crate) struct ReviewPage {
    pub html: String,
    pub text: PageText,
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

/// The build of `puzzle review`: the HTML with sources, and the comments moved to where their
/// text is now.
pub(crate) struct ReviewBuilder {
    pub store: Store,
}

impl Builder for ReviewBuilder {
    fn build(&self, workspace: &Workspace, target: &Target) -> Outcome {
        let BuildReport {
            targets,
            diagnostics,
        } = puzzle_build::review(workspace, &target.id);
        let mut outcome = Outcome::failed(diagnostics);
        if let Some(report) = targets.into_iter().next() {
            outcome.html = report.html;
            outcome.inputs = report.inputs;
            outcome.diagnostics.extend(report.diagnostics);
        }
        if outcome.ok()
            && let Some(path) = &outcome.html
        {
            match self.page(path) {
                Ok(page) => outcome.page = Some(Arc::new(page)),
                Err(d) => outcome.diagnostics.extend(d),
            }
        }
        outcome
    }
}

impl ReviewBuilder {
    fn page(&self, path: &Path) -> Result<ReviewPage, Diagnostics> {
        let failed = |message| Diagnostics::from(Diagnostic::new(codes::E_HTML_RENDER, message));
        let html = std::fs::read_to_string(path)
            .map_err(|e| failed(format!("cannot read {}: {e}", path.display())))?;
        let text = puzzle_html::page_text(&html).map_err(failed)?;
        self.store.update(|review| review.track(&text))?;
        Ok(ReviewPage { html, text })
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
