//! Lint settings. `puzzle-cli` fills these from `puzzle-config`'s `[lint]`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use puzzle_diag::Severity;
use serde_json::{Map, Value};

use crate::catalog;

/// A named group of rules that is switched on together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Preset {
    JaSpacing,
    JaTechnicalWriting,
    /// Links to headings and files that do not exist.
    Links,
    /// English spelling, repeated words and articles.
    En,
}

/// A word or `/regular expression/flags` the text must not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forbid {
    pub pattern: String,
    pub message: String,
    pub severity: Severity,
}

/// A link of a file to a heading its document does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenHeading {
    /// The link target without `#`.
    pub id: String,
    /// The heading ID that was probably meant.
    pub suggestion: Option<String>,
    /// Where the link is, 1-based, the column in characters. Used when the link is
    /// not written as `[text](#id)`.
    pub line: u32,
    pub column: u32,
}

/// Why a URL counts as dead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadUrl {
    pub reason: String,
    pub severity: Severity,
}

/// The setting of one rule in `[lint.rules]`: on or off, or its options.
///
/// Option names are textlint's, for example `lintStyledNode` or `space`.
/// `severity` (`"error"` or `"warning"`) is Puzzle's own, for every rule.
#[derive(Debug, Clone, PartialEq)]
pub enum RuleSetting {
    Enabled(bool),
    Options(Map<String, Value>),
}

/// Everything `lint` needs besides the files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LintConfig {
    /// Rule groups that are on with their default options.
    pub presets: Vec<Preset>,
    /// Per-rule settings. Keys are rule IDs, with or without textlint's group
    /// prefix (`ja-spacing/`).
    pub rules: BTreeMap<String, RuleSetting>,
    /// prh dictionaries. Relative paths are resolved from the current directory.
    pub prh: Vec<PathBuf>,
    /// Morphological analysis dictionary, read when a rule that needs it is on.
    pub dictionary: Option<PathBuf>,
    /// Words, or `/regular expressions/flags`, that no rule reports. Rules
    /// about whole sentences or links do not look at it.
    pub allow: Vec<String>,
    pub forbid: Vec<Forbid>,
    /// What `link-heading` reports, by file (the paths given to
    /// [`crate::lint`]).
    pub broken_headings: BTreeMap<PathBuf, Vec<BrokenHeading>>,
    /// What `link-url` reports, by URL without the fragment.
    pub dead_urls: BTreeMap<String, DeadUrl>,
}

impl LintConfig {
    /// Lays `rules` over the settings; a rule named in both takes the new one.
    pub fn override_rules(&mut self, rules: &BTreeMap<String, RuleSetting>) {
        for (key, setting) in rules {
            let id = catalog::normalize_key(key);
            self.rules.retain(|k, _| catalog::normalize_key(k) != id);
            self.rules.insert(key.clone(), setting.clone());
        }
    }

    /// Whether the rule `id` is on.
    pub fn uses(&self, id: &str) -> bool {
        catalog::select(self)
            .enabled
            .iter()
            .any(|e| e.info.id == id)
    }
}
