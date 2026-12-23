//! `en-spelling`, `en-repeated-word` and `en-article`: the English rules.
//! Grammar is not checked.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use spellbook::Dictionary;

use super::{Ctx, JAPANESE, Rule, Violation};
use crate::doc::{Doc, Kind};
use crate::static_regex;

static JAPANESE_CHAR: LazyLock<Regex> = LazyLock::new(|| static_regex(JAPANESE));
static LOWER_WORD: LazyLock<Regex> = LazyLock::new(|| static_regex(r"\b[a-z]{2,}\b"));
/// A run of letters, digits, `_` and apostrophes.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| static_regex(r"[\p{Alphabetic}\p{N}_'’]+"));

/// SCOWL's American and British word lists. A word is right when either has it.
#[allow(
    clippy::expect_used,
    reason = "the word lists are part of the program and read by the test suite"
)]
static DICTIONARIES: LazyLock<[Dictionary; 2]> = LazyLock::new(|| {
    let read = |aff, dic| Dictionary::new(aff, dic).expect("bundled word list");
    [
        read(
            include_str!("../data/en_US.aff"),
            include_str!("../data/en_US.dic"),
        ),
        read(
            include_str!("../data/en_GB-ise.aff"),
            include_str!("../data/en_GB-ise.dic"),
        ),
    ]
});

/// Words that start with a vowel letter and a consonant sound (`a unit`).
#[allow(
    clippy::expect_used,
    reason = "a constant pattern exercised by the test suite"
)]
static CONSONANT_SOUND: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(r"^(uni(?!n|m)|us[aeiu]|ut[ie]|eu|one\b|once|ubiq|ura|uro)")
        .expect("valid pattern")
});
/// Words that start with `h` and a vowel sound (`an hour`).
static VOWEL_SOUND: LazyLock<Regex> = LazyLock::new(|| static_regex(r"^(hour|honest|hono|heir)"));
/// Words that do not follow an article, so the `a` before them is a name
/// (`option a is`).
const NOT_AFTER_ARTICLE: [&str; 10] =
    ["and", "are", "as", "at", "if", "in", "is", "of", "on", "or"];

/// The texts of the English paragraphs, headings and table cells, with their
/// offsets: no Japanese in the block and three or more lower-case words, which
/// leaves out cells with IDs only. Code, URLs and HTML are not text.
fn english_texts<'a>(doc: &Doc<'a>) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    for (index, node) in doc.nodes.iter().enumerate() {
        if !matches!(node.kind, Kind::Paragraph | Kind::Heading | Kind::TableCell) {
            continue;
        }
        let texts: Vec<(usize, &str)> = doc
            .descendants(index)
            .into_iter()
            .map(|i| &doc.nodes[i])
            .filter(|n| n.kind == Kind::Text)
            // The text of a bare URL is the URL.
            .filter(|n| {
                n.parent
                    .is_none_or(|p| doc.nodes[p].kind != Kind::Link || doc.raw(p).starts_with('['))
            })
            .map(|n| (n.start, doc.slice(n)))
            .collect();
        let words: usize = texts
            .iter()
            .map(|(_, t)| LOWER_WORD.find_iter(t).count())
            .sum();
        if words >= 3 && !texts.iter().any(|(_, t)| JAPANESE_CHAR.is_match(t)) {
            out.extend(texts);
        }
    }
    out
}

/// The words of `text` with their offsets, without quotes around them.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    TOKEN.find_iter(text).filter_map(|m| {
        let word = m.as_str().trim_start_matches(['\'', '’']);
        let start = m.end() - word.len();
        let word = word.trim_end_matches(['\'', '’']);
        (!word.is_empty()).then_some((start, word))
    })
}

fn is_lower(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_lowercase())
}

/// The word to look up, when `word` at `start` is one: three letters or more,
/// lower case after the first, not part of a path, an option or an entity.
fn spelled<'a>(text: &str, start: usize, word: &'a str) -> Option<&'a str> {
    let before = text[..start].chars().next_back();
    if matches!(before, Some('.' | '/' | '@' | '\\' | '=' | '-')) {
        return None;
    }
    if before == Some('&') && text[start + word.len()..].starts_with(';') {
        return None;
    }
    let word = word
        .strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word);
    (word.len() >= 3 && word.as_bytes()[0].is_ascii_alphabetic() && is_lower(&word[1..]))
        .then_some(word)
}

/// The message for a word no dictionary has.
fn misspelling(word: &str) -> Option<String> {
    let dictionaries = &*DICTIONARIES;
    if dictionaries.iter().any(|d| d.check(word)) {
        return None;
    }
    let mut suggestions = Vec::new();
    dictionaries[0].suggest(word, &mut suggestions);
    let quoted: Vec<String> = suggestions
        .iter()
        .take(3)
        .map(|s| format!("\"{s}\""))
        .collect();
    let mut message = format!("\"{word}\" is not in the dictionary");
    if let Some((last, rest)) = quoted.split_last() {
        message.push_str("; did you mean ");
        if !rest.is_empty() {
            message.push_str(&rest.join(", "));
            message.push_str(" or ");
        }
        message.push_str(last);
        message.push('?');
    }
    Some(message)
}

macro_rules! english_rule {
    ($(#[$doc:meta])* $name:ident, $check:expr) => {
        $(#[$doc])*
        pub(crate) struct $name {
            name: String,
        }

        impl $name {
            pub(crate) fn new(name: String) -> Self {
                Self { name }
            }
        }

        impl Rule for $name {
            fn name(&self) -> &str {
                &self.name
            }

            fn fixable(&self) -> bool {
                false
            }

            fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
                $check(ctx, out);
            }
        }
    };
}

english_rule!(
    /// Words no dictionary has.
    EnSpelling,
    check_spelling
);
english_rule!(
    /// The same word twice in a row.
    EnRepeatedWord,
    check_repeated
);
english_rule!(
    /// `a` before a vowel sound and `an` before a consonant sound.
    EnArticle,
    check_article
);

fn check_spelling(ctx: &Ctx, out: &mut Vec<Violation>) {
    // Making suggestions takes about 10 ms a word.
    let mut known: HashMap<&str, Option<String>> = HashMap::new();
    for (offset, text) in english_texts(ctx.doc) {
        for (start, word) in words(text) {
            let Some(word) = spelled(text, start, word) else {
                continue;
            };
            if let Some(message) = known.entry(word).or_insert_with(|| misspelling(word)) {
                out.push(Violation {
                    index: offset + start,
                    message: message.clone(),
                    fix: None,
                });
            }
        }
    }
}

fn check_repeated(ctx: &Ctx, out: &mut Vec<Violation>) {
    for (offset, text) in english_texts(ctx.doc) {
        let mut previous: Option<(usize, &str)> = None;
        for (start, word) in words(text) {
            if let Some((end, before)) = previous
                && text[end..start].trim().is_empty()
                && word.bytes().all(|b| b.is_ascii_alphabetic())
                && word.eq_ignore_ascii_case(before)
                && !["had", "that"].contains(&word.to_ascii_lowercase().as_str())
            {
                out.push(Violation {
                    index: offset + start,
                    message: format!("\"{word}\" is repeated"),
                    fix: None,
                });
            }
            previous = Some((start + word.len(), word));
        }
    }
}

fn check_article(ctx: &Ctx, out: &mut Vec<Violation>) {
    for (offset, text) in english_texts(ctx.doc) {
        let mut previous: Option<(usize, &str)> = None;
        for (start, word) in words(text) {
            let article = previous.replace((start, word));
            let Some((at, article)) = article else {
                continue;
            };
            // Abbreviations are read letter by letter or as a word, which the
            // text does not tell, so only lower-case words count.
            if !text[at + article.len()..start].trim().is_empty()
                || word.len() < 2
                || !is_lower(word)
                || NOT_AFTER_ARTICLE.contains(&word)
            {
                continue;
            }
            // A capital inside a sentence is a name (`Type A error`).
            let lead = text[..at].trim_end();
            let capital = article.starts_with('A');
            if capital && !(lead.is_empty() || lead.ends_with(['.', '!', '?', ':', '('])) {
                continue;
            }
            let vowel = if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
                !CONSONANT_SOUND.is_match(word).unwrap_or(true)
            } else {
                VOWEL_SOUND.is_match(word)
            };
            let right = match article {
                "a" | "A" if vowel => "an",
                "an" | "An" if !vowel => "a",
                _ => continue,
            };
            out.push(Violation {
                index: offset + at,
                message: format!("use \"{right}\" before \"{word}\""),
                fix: None,
            });
        }
    }
}
