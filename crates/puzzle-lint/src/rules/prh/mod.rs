//! The `prh` rule: a prh dictionary applied to the text nodes.
//!
//! The behaviour follows prh 5.4 and textlint-rule-prh 6.1: the text of a
//! node is cut into paragraphs at blank lines, every dictionary rule is
//! applied to each paragraph, `prh:disable` comments switch rules off, and
//! overlapping matches are resolved before they are reported.

mod dict;

use std::path::{Path, PathBuf};

use fancy_regex::Regex;
use regex::Regex as PlainRegex;
use serde_json::{Map, Value};

use crate::doc::Kind;
use crate::fixer::Fix;
use crate::rules::{Ctx, Rule, Violation};
use dict::{Dictionary, Diff};

pub(crate) struct Prh {
    name: String,
    dictionary: Dictionary,
    ignored: Vec<Kind>,
    pragma: PlainRegex,
}

impl Prh {
    /// Builds the rule from the dictionaries of `[lint] prh` and the rule's
    /// own options (`rulePaths`, `ruleContents` and the `check*` switches).
    pub(crate) fn new(
        name: String,
        config_paths: &[PathBuf],
        options: Option<&Map<String, Value>>,
    ) -> Result<Self, String> {
        let empty = Map::new();
        let options = options.unwrap_or(&empty);
        let flag =
            |key: &str, default: bool| options.get(key).and_then(Value::as_bool).unwrap_or(default);

        let mut paths = config_paths.to_vec();
        for p in options
            .get("rulePaths")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(p) = p.as_str() {
                paths.push(PathBuf::from(p));
            }
        }
        let mut dictionary = dict::load_all(&paths)?;
        let mut contents: Option<Dictionary> = None;
        for text in options
            .get("ruleContents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(text) = text.as_str() else { continue };
            let next = dict::load_str(Path::new(""), text, false)?;
            match contents.as_mut() {
                None => contents = Some(next),
                Some(c) => c.merge(next)?,
            }
        }
        if let Some(contents) = contents {
            match dictionary.as_mut() {
                None => dictionary = Some(contents),
                Some(d) => d.merge(contents)?,
            }
        }
        let dictionary = dictionary
            .ok_or("the prh rule is on but no dictionary is given: set `[lint] prh`".to_string())?;

        let mut ignored = Vec::new();
        for (key, kind, default) in [
            ("checkLink", Kind::Link, false),
            ("checkBlockQuote", Kind::BlockQuote, false),
            ("checkEmphasis", Kind::Emphasis, false),
        ] {
            if !flag(key, default) {
                ignored.push(kind);
            }
        }
        if !flag("checkHeader", true) {
            ignored.push(Kind::Heading);
        }
        if !flag("checkParagraph", true) {
            ignored.push(Kind::Paragraph);
        }
        Ok(Self {
            name,
            dictionary,
            ignored,
            pragma: crate::static_regex("(?m)^(?:.*?)prh:disable(?::([^\\n\\s]*))?"),
        })
    }

    /// `Engine.makeChangeSet` for one text.
    fn changes(&self, text: &str) -> Vec<Diff> {
        let mut diffs = Vec::new();
        for (index, content) in paragraphs(text) {
            diffs.extend(self.paragraph(index, content));
        }
        dict::normalize(diffs)
    }

    /// `Paragraph.makeDiffs`.
    fn paragraph(&self, index: usize, content: &str) -> Vec<Diff> {
        let mut ignore_all = false;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        let mut ignore_patterns: Vec<Regex> = Vec::new();
        for caps in self.pragma.captures_iter(content) {
            let whole = crate::group(&caps, 0);
            match caps.get(1).map(|g| g.as_str()).filter(|g| !g.is_empty()) {
                None => ignore_all = true,
                Some(pattern) => {
                    ranges.push((whole.start(), whole.end()));
                    if let Ok(re) = Regex::new(&format!("({pattern})")) {
                        ignore_patterns.push(re);
                    }
                }
            }
        }
        if ignore_all {
            return Vec::new();
        }
        let mut diffs: Vec<Diff> = Vec::new();
        for rule in &self.dictionary.rules {
            diffs.extend(rule.apply(content));
        }
        diffs.retain(|d| {
            ranges.iter().all(|&(s, t)| {
                // `Diff.isCollide`: a partial overlap, not containment.
                !((s < d.index && d.index < t) || (d.index < s && s < d.tail))
            })
        });
        diffs.retain(|d| {
            let matched = &content[d.index..d.tail];
            !ignore_patterns
                .iter()
                .any(|re| re.is_match(matched).unwrap_or(false))
        });
        for d in &mut diffs {
            d.index += index;
            d.tail += index;
        }
        diffs
    }
}

/// The text cut at runs of two or more newlines: `(start, paragraph)`.
fn paragraphs(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut last = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && bytes.get(i + 1) == Some(&b'\n') {
            out.push((last, &text[last..i]));
            while i < bytes.len() && bytes[i] == b'\n' {
                i += 1;
            }
            last = i;
        } else {
            i += 1;
        }
    }
    out.push((last, &text[last..]));
    out
}

impl Rule for Prh {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || doc.has_ancestor(i, &self.ignored) {
                continue;
            }
            let text = doc.slice(node);
            for diff in self.changes(text) {
                let actual = &text[diff.index..diff.tail];
                if actual == diff.new_text {
                    continue;
                }
                let suffix = diff.prh.as_ref().map_or_default(|p| format!("\n{p}"));
                let (start, end) = (node.start + diff.index, node.start + diff.tail);
                out.push(Violation {
                    index: start,
                    message: format!("{actual} => {}{suffix}", diff.new_text),
                    fix: Some(Fix {
                        start,
                        end,
                        text: diff.new_text,
                    }),
                });
            }
        }
    }
}
