//! The character-class rules of `textlint-rule-preset-ja-technical-writing`
//! that look at one text node at a time: `no-nfd`, `no-hankaku-kana`,
//! `no-zero-width-spaces`, `no-invalid-control-character`,
//! `no-exclamation-question-mark`, `ja-unnatural-alphabet` and
//! `max-kanji-continuous-len`.

use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization;

use super::{Ctx, Rule, Violation};
use crate::control_names::NAMES;
use crate::doc::Kind;
use crate::fixer::Fix;
use crate::jsre;
use crate::text::u16_len;

/// Ancestors that make textlint's rules skip a text node.
const SKIPPED_PARENTS: [Kind; 4] = [Kind::Link, Kind::Image, Kind::BlockQuote, Kind::Emphasis];

pub(super) fn opt_bool(options: Option<&Map<String, Value>>, key: &str) -> Option<bool> {
    options.and_then(|o| o.get(key)).and_then(Value::as_bool)
}

/// A positive number option; `0`, like a missing one, gives the default.
pub(super) fn opt_count(options: Option<&Map<String, Value>>, key: &str, default: usize) -> usize {
    options
        .and_then(|o| o.get(key))
        .and_then(Value::as_u64)
        .filter(|n| *n > 0)
        .map_or(default, |n| n as usize)
}

pub(super) fn opt_strings(options: Option<&Map<String, Value>>, key: &str) -> Option<Vec<String>> {
    options
        .and_then(|o| o.get(key))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
}

pub(super) fn opt_str<'a>(options: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    options.and_then(|o| o.get(key)).and_then(Value::as_str)
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "every call site fills an Option<Fix> field, so the Option stays at the boundary"
)]
fn fix(start: usize, end: usize, text: impl Into<String>) -> Option<Fix> {
    Some(Fix {
        start,
        end,
        text: text.into(),
    })
}

// --- no-nfd -------------------------------------------------------------

/// `no-nfd`: a voiced sound mark written as a separate character.
pub(crate) struct NoNfd {
    name: String,
}

impl NoNfd {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoNfd {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    #[allow(clippy::expect_used, reason = "invariant: index > 0")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || doc.has_ancestor(i, &SKIPPED_PARENTS) {
                continue;
            }
            let text = doc.slice(node);
            for (index, mark) in text.char_indices() {
                if !matches!(mark, '\u{309b}' | '\u{309c}' | '\u{309a}' | '\u{3099}') || index == 0
                {
                    continue;
                }
                let prev = text[..index].chars().next_back().expect("index > 0");
                let pair = format!("{prev}{mark}");
                let nfd = pair
                    .replacen('\u{309b}', "\u{3099}", 1)
                    .replacen('\u{309c}', "\u{309a}", 1);
                let expected: String = nfd.nfc().collect();
                let start = node.start + index - prev.len_utf8();
                out.push(Violation {
                    index: node.start + index,
                    message: format!(
                        "Disallow to use NFD(well-known as UTF8-MAC 濁点): \"{pair}\" => \"{expected}\""
                    ),
                    fix: fix(start, node.start + index + mark.len_utf8(), expected),
                });
            }
        }
    }
}

// --- no-hankaku-kana ----------------------------------------------------

/// `no-hankaku-kana`: half-width katakana.
pub(crate) struct NoHankakuKana {
    name: String,
    re: Regex,
}

impl NoHankakuKana {
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            re: crate::static_regex("[\\u{ff61}-\\u{ff9f}]+"),
        }
    }
}

impl Rule for NoHankakuKana {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || !doc.is_plain_str(i) {
                continue;
            }
            for m in self.re.find_iter(doc.slice(node)) {
                let (start, end) = (node.start + m.start(), node.start + m.end());
                out.push(Violation {
                    index: start,
                    message: format!("Disallow to use 半角カタカナ: \"{}\"", m.as_str()),
                    fix: fix(start, end, m.as_str().nfkc().collect::<String>()),
                });
            }
        }
    }
}

// --- no-zero-width-spaces -----------------------------------------------

/// `no-zero-width-spaces`: U+200B.
pub(crate) struct NoZeroWidthSpaces {
    name: String,
}

impl NoZeroWidthSpaces {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoZeroWidthSpaces {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for node in doc.nodes.iter().filter(|n| n.kind == Kind::Text) {
            for (index, _) in doc.slice(node).match_indices('\u{200b}') {
                let start = node.start + index;
                out.push(Violation {
                    index: start,
                    message: "Zero width space is disallowed.".into(),
                    fix: fix(start, start + '\u{200b}'.len_utf8(), ""),
                });
            }
        }
    }
}

// --- no-invalid-control-character ---------------------------------------

/// `no-invalid-control-character`: control characters other than tab and
/// line breaks, and bidirectional formatting characters.
pub(crate) struct NoInvalidControlCharacter {
    name: String,
    allow: Vec<String>,
    check_code: bool,
    check_image: bool,
}

impl NoInvalidControlCharacter {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self {
            name,
            allow: opt_strings(options, "allow").unwrap_or_default(),
            check_code: opt_bool(options, "checkCode").unwrap_or(false),
            check_image: opt_bool(options, "checkImage").unwrap_or(true),
        }
    }
}

fn is_invalid_control(c: char) -> bool {
    matches!(c,
        '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}'
        | '\u{80}'..='\u{9f}' | '\u{202a}'..='\u{202e}')
}

impl Rule for NoInvalidControlCharacter {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for node in &doc.nodes {
            let checked = match node.kind {
                Kind::Text => true,
                Kind::CodeBlock | Kind::InlineCode => self.check_code,
                Kind::Image => self.check_image,
                _ => false,
            };
            if !checked {
                continue;
            }
            for (index, c) in doc.slice(node).char_indices() {
                if !is_invalid_control(c) || self.allow.iter().any(|a| *a == c.to_string()) {
                    continue;
                }
                let name = NAMES
                    .iter()
                    .find(|(code, _)| *code == c as u32)
                    .map_or("", |(_, name)| *name);
                let start = node.start + index;
                out.push(Violation {
                    index: start,
                    message: format!(
                        "Found invalid control character({name} \\u{:04x})",
                        c as u32
                    ),
                    fix: fix(start, start + c.len_utf8(), ""),
                });
            }
        }
    }
}

// --- no-exclamation-question-mark ---------------------------------------

/// `no-exclamation-question-mark`: `!`, `?`, `！` and `？`.
pub(crate) struct NoExclamationQuestionMark {
    name: String,
    allow: Vec<FancyRegex>,
    /// Half-width `!`, `?`, full-width `！`, `？`: whether each is allowed.
    allowed: [bool; 4],
}

impl NoExclamationQuestionMark {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let mut patterns = opt_strings(options, "allow").unwrap_or_default();
        patterns.push("Yahoo!".to_string());
        let allow = patterns
            .iter()
            .map(|p| jsre::pattern_regex(p))
            .collect::<Result<Vec<_>, _>>()?;
        let flag = |key: &str| opt_bool(options, key).unwrap_or(false);
        Ok(Self {
            name,
            allow,
            allowed: [
                flag("allowHalfWidthExclamation"),
                flag("allowHalfWidthQuestion"),
                flag("allowFullWidthExclamation"),
                flag("allowFullWidthQuestion"),
            ],
        })
    }
}

impl Rule for NoExclamationQuestionMark {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || doc.has_ancestor(i, &SKIPPED_PARENTS) {
                continue;
            }
            let text = doc.slice(node);
            let ignored = jsre::match_ranges(text, &self.allow);
            // The checks run in this order: `!`, `?`, `！`, `？`.
            for (mark, allowed) in [
                ('!', self.allowed[0]),
                ('?', self.allowed[1]),
                ('！', self.allowed[2]),
                ('？', self.allowed[3]),
            ] {
                if allowed {
                    continue;
                }
                for (index, _) in text.match_indices(mark) {
                    if ignored.iter().any(|&(s, e)| s <= index && index <= e) {
                        continue;
                    }
                    out.push(Violation {
                        index: node.start + index,
                        message: format!("Disallow to use \"{mark}\"."),
                        fix: None,
                    });
                }
            }
        }
    }
}

// --- ja-unnatural-alphabet ----------------------------------------------

/// `ja-unnatural-alphabet`: a single Latin letter between Japanese characters,
/// typical of a keystroke the input method did not take.
pub(crate) struct UnnaturalAlphabet {
    name: String,
    re: Regex,
    allow: Vec<FancyRegex>,
}

impl UnnaturalAlphabet {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        // The package reads UTF-16 units: any supplementary character ends in a
        // unit that counts as Japanese before the letter, and the ones of
        // plane 2 start with one that counts after it.
        let bmp = "[々〇〻\\u{3400}-\\u{4DBF}\\u{4E00}-\\u{9FFF}\\u{F900}-\\u{FAFF}]|[\\u{FF00}-\\u{FFEF}]|[ぁ-んァ-ヶー。、・−]";
        let before = format!("(?:{bmp}|[\\u{{10000}}-\\u{{10FFFF}}])");
        let after = format!("(?:{bmp}|[\\u{{20000}}-\\u{{2FFFF}}])");
        let re = Regex::new(&format!("{before}([a-zA-Zａ-ｚＡ-Ｚ]){after}"))
            .map_err(|e| e.to_string())?;
        let mut patterns = opt_strings(options, "allow").unwrap_or_else(|| {
            ["a", "i", "u", "e", "o", "n", "/[A-Z]/"]
                .map(String::from)
                .to_vec()
        });
        if opt_bool(options, "allowCommonCase").unwrap_or(true) {
            patterns.extend(
                [
                    "/[a-zA-Zａ-ｚＡ-Ｚ]言語/",
                    "/[x-zX-Z]座標/",
                    "/[x-zX-Z]軸/",
                    "/Eメール/i",
                ]
                .map(String::from),
            );
        }
        let allow = patterns
            .iter()
            .map(|p| jsre::pattern_regex(p))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { name, re, allow })
    }
}

impl Rule for UnnaturalAlphabet {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    #[allow(clippy::expect_used, reason = "invariant: the letter is in the match")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for node in doc.nodes.iter().filter(|n| n.kind == Kind::Text) {
            let text = doc.slice(node);
            let ignored = jsre::match_ranges(text, &self.allow);
            for caps in self.re.captures_iter(text) {
                let (whole, letter) = (crate::group(&caps, 0), crate::group(&caps, 1));
                // `indexOf(group, match.index)`: the first such letter from the
                // start of the match, which is not always the captured one.
                let index = whole.start()
                    + text[whole.start()..]
                        .find(letter.as_str())
                        .expect("the letter is in the match");
                if ignored.iter().any(|&(s, e)| s <= index && index <= e) {
                    continue;
                }
                out.push(Violation {
                    index: node.start + index,
                    message: format!("不自然なアルファベットがあります: {}", letter.as_str()),
                    fix: None,
                });
            }
        }
    }
}

// --- max-kanji-continuous-len -------------------------------------------

/// `max-kanji-continuous-len`: too many kanji in a row.
pub(crate) struct MaxKanjiContinuousLen {
    name: String,
    re: Regex,
    max: usize,
    allow: Vec<String>,
}

impl MaxKanjiContinuousLen {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self {
            name,
            re: crate::static_regex(
                "[々〇〻\\u{3400}-\\u{9FFF}\\u{F900}-\\u{FAFF}\\u{20000}-\\u{2FFFF}]+",
            ),
            max: opt_count(options, "max", 5),
            allow: opt_strings(options, "allow").unwrap_or_default(),
        }
    }
}

impl Rule for MaxKanjiContinuousLen {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || doc.has_ancestor(i, &SKIPPED_PARENTS) {
                continue;
            }
            for m in self.re.find_iter(doc.slice(node)) {
                // `text.length` counts UTF-16 units.
                if u16_len(m.as_str()) <= self.max || self.allow.iter().any(|a| a == m.as_str()) {
                    continue;
                }
                out.push(Violation {
                    index: node.start + m.start(),
                    message: format!("漢字が{}つ以上連続しています: {}", self.max + 1, m.as_str()),
                    fix: None,
                });
            }
        }
    }
}
