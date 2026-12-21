//! The headings of the workspace's documents, as the model sees them.
//!
//! `puzzle-build` implements [`DocIndex`]; the model asks it for the outline of
//! a build target when a check refers to a document (`basis`, `reference`,
//! `scope` of the test domain) and when `export` lists the documents.
//!
//! Heading matching for `basis` and coverage (spec section 7) lives in the
//! test domain (`domains/test/basis.rs`), which calls [`DocIndex::outline`].

use puzzle_diag::{Diagnostics, Span};

/// The documents of the workspace, by build target id.
pub trait DocIndex: Sync {
    /// The outline of `target_id`; `None` when there is no such target, an
    /// error when the target could not be read.
    fn outline(&self, target_id: &str) -> Option<Result<&Outline, Diagnostics>>;
}

/// A document's title (its first H1) and its H2 to H6 headings in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    pub title: String,
    pub headings: Vec<OutlineHeading>,
}

/// One heading. `number` is the number the build prints (`7.4.1.`, or empty
/// when the level is not numbered); `text` is the heading without a number
/// written in the source; `parent` is the index of the nearest shallower
/// heading before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineHeading {
    pub level: u8,
    pub number: String,
    pub text: String,
    pub parent: Option<usize>,
    pub span: Option<Span>,
}
