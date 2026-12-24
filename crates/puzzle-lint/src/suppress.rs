//! Comments in the text that switch rules off:
//! `<!-- puzzle-lint-disable [rule...] -->` to the matching
//! `<!-- puzzle-lint-enable [rule...] -->`, and
//! `<!-- puzzle-lint-disable-line [rule...] -->` for its own line.

use std::sync::LazyLock;

use regex::Regex;

use crate::catalog::normalize_key;
use crate::doc::{Doc, Kind};
use crate::{group, static_regex};

/// What the text of a comment of this module starts with.
pub(crate) const PREFIX: &str = "puzzle-lint-";

static COMMENT: LazyLock<Regex> = LazyLock::new(|| {
    static_regex(r"<!--\s*puzzle-lint-(disable-line|disable|enable)(?:\s+([^>]*?))?\s*-->")
});

struct Switch {
    /// Where the comment starts.
    at: usize,
    off: bool,
    /// The rules it names; empty means every rule.
    rules: Vec<String>,
}

impl Switch {
    fn names(&self, id: &str) -> bool {
        self.rules.is_empty() || self.rules.iter().any(|r| r == id)
    }
}

/// The comments of one text.
pub(crate) struct Suppressions {
    /// `disable` and `enable`, in text order.
    switches: Vec<Switch>,
    /// `disable-line`: the byte range of the line, and the comment.
    lines: Vec<(usize, usize, Switch)>,
}

impl Suppressions {
    pub(crate) fn of(doc: &Doc) -> Self {
        let mut switches = Vec::new();
        let mut lines = Vec::new();
        // Only HTML nodes: the same text in code is an example.
        for node in doc.nodes.iter().filter(|n| n.kind == Kind::Html) {
            for caps in COMMENT.captures_iter(doc.slice(node)) {
                let at = node.start + group(&caps, 0).start();
                let action = &caps[1];
                let switch = Switch {
                    at,
                    off: action != "enable",
                    rules: caps
                        .get(2)
                        .map_or("", |m| m.as_str())
                        .split(|c: char| c == ',' || c.is_whitespace())
                        .filter(|name| !name.is_empty())
                        .map(|name| normalize_key(name).to_string())
                        .collect(),
                };
                if action == "disable-line" {
                    let start = doc.src[..at].rfind('\n').map_or(0, |n| n + 1);
                    let end = doc.src[at..].find('\n').map_or(doc.src.len(), |n| at + n);
                    lines.push((start, end, switch));
                } else {
                    switches.push(switch);
                }
            }
        }
        Self { switches, lines }
    }

    /// Whether a finding of rule `id` at the byte offset `index` is switched off.
    pub(crate) fn covers(&self, id: &str, index: usize) -> bool {
        self.switches
            .iter()
            .rev()
            .find(|s| s.at <= index && s.names(id))
            .is_some_and(|s| s.off)
            || self
                .lines
                .iter()
                .any(|(start, end, s)| (*start..=*end).contains(&index) && s.names(id))
    }
}
