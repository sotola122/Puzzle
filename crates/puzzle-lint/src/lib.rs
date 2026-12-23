//! Prose lint: the 35 Japanese rules of textlint and md-docs, three English
//! rules, forbidden words and broken links. The `ja-spacing` rules, `prh` and
//! `validate-section-refs` need nothing else. Of the
//! `ja-technical-writing` rules, `max-ten` and the rules that read parts of
//! speech need a morphological analysis dictionary: a `vibrato`-compiled
//! IPADIC named in [`LintConfig::dictionary`]. Without it, enabling one is an
//! `E_LINT_DICTIONARY` error that names the rules.
//!
//! Whether a heading exists and whether a URL answers is not known from one
//! file, so the caller finds out and passes [`LintConfig::broken_headings`]
//! and [`LintConfig::dead_urls`].
//!
//! ```
//! use puzzle_lint::{LintConfig, Preset, lint_text};
//!
//! let config = LintConfig {
//!     presets: vec![Preset::JaSpacing],
//!     ..LintConfig::default()
//! };
//! let report = lint_text("（ これは例です）", &config, false).unwrap();
//! assert_eq!(report.messages.len(), 1);
//! assert_eq!(report.messages[0].rule, "ja-spacing/ja-no-space-around-parentheses");
//! ```

mod catalog;
mod config;
mod control_names;
mod doc;
mod fixer;
mod jsre;
mod linter;
mod morph;
mod report;
mod rules;
mod sentence;
mod sentence_english;
mod strsrc;
mod stylish;
mod suppress;
mod text;

pub use config::{BrokenHeading, DeadUrl, Forbid, LintConfig, Preset, RuleSetting};
pub use linter::{Linter, lint};
pub use report::{FileReport, LintReport, Message};
pub use rules::external_urls;
pub use stylish::stylish;

use std::path::Path;

use puzzle_diag::Diagnostics;

/// Lints one text without a file. The report's path is empty.
pub fn lint_text(text: &str, config: &LintConfig, fix: bool) -> Result<FileReport, Diagnostics> {
    Ok(Linter::new(config)?.check_text(Path::new(""), text, fix))
}

/// Compiles a regex literal. The literals are constants exercised by the tests,
/// so a failure here is a programming error, not an input error.
#[allow(
    clippy::expect_used,
    reason = "regex literals are compile-time constants checked by the test suite"
)]
pub(crate) fn static_regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("invalid regex literal")
}

/// Returns capture group `index`, which the calling pattern guarantees to
/// have matched.
#[allow(
    clippy::expect_used,
    reason = "callers pass a group that exists in, and always participates in, their pattern"
)]
pub(crate) fn group<'t>(caps: &regex::Captures<'t>, index: usize) -> regex::Match<'t> {
    caps.get(index)
        .expect("capture group participates in the match")
}

/// [`group`] for `fancy_regex` captures.
#[allow(
    clippy::expect_used,
    reason = "callers pass a group that exists in, and always participates in, their pattern"
)]
pub(crate) fn fancy_group<'t>(
    caps: &fancy_regex::Captures<'t>,
    index: usize,
) -> fancy_regex::Match<'t> {
    caps.get(index)
        .expect("capture group participates in the match")
}
