//! Lint settings. `puzzle-cli` fills these from `puzzle-config`'s `[lint]`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

/// A named group of rules that is switched on together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Preset {
    JaSpacing,
    JaTechnicalWriting,
}

/// The setting of one rule in `[lint.rules]`: on or off, or its options.
///
/// Option names are textlint's, for example `lintStyledNode` or `space`.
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
    /// Morphological analysis dictionary. Not read before the part-of-speech
    /// rules exist.
    pub dictionary: Option<PathBuf>,
}
