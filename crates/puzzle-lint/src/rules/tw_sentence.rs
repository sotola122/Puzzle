//! The rules of `textlint-rule-preset-ja-technical-writing` that work on the
//! sentences of a paragraph: `sentence-length`, `max-comma`, `max-ten` and
//! `no-unmatched-pair`.

use fancy_regex::Regex as FancyRegex;
use serde_json::{Map, Value};

use super::tw_chars::{opt_bool, opt_count, opt_str, opt_strings};
use super::{Ctx, Rule, Violation};
use crate::doc::{Doc, Kind};
use crate::jsre;
use crate::morph::Token;
use crate::sentence::{DEFAULT_SEPARATORS, Sentence, split};
use crate::strsrc::{Replace, SNode, SType, StringSource, sentence_node};
use crate::text::{LineIndex, byte_at_u16, u16_len};

fn paragraphs<'a>(doc: &'a Doc<'_>) -> impl Iterator<Item = usize> + 'a {
    doc.nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == Kind::Paragraph)
        .map(|(i, _)| i)
}

// --- sentence-length ----------------------------------------------------

/// `sentence-length`: a sentence with more than `max` characters.
pub(crate) struct SentenceLength {
    name: String,
    max: usize,
    skip_patterns: Vec<FancyRegex>,
    skip_url_string_link: bool,
    by_code_points: bool,
}

impl SentenceLength {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let max = options
            .and_then(|o| o.get("max"))
            .and_then(Value::as_u64)
            .map_or(100, |n| n as usize);
        let patterns = opt_strings(options, "skipPatterns")
            .or_else(|| opt_strings(options, "exclusionPatterns"))
            .unwrap_or_default();
        Ok(Self {
            name,
            max,
            skip_patterns: patterns
                .iter()
                .map(|p| jsre::pattern_regex(p))
                .collect::<Result<_, _>>()?,
            skip_url_string_link: opt_bool(options, "skipUrlStringLink").unwrap_or(true),
            by_code_points: opt_str(options, "countBy").is_some_and(|c| c != "codeunits"),
        })
    }

    fn len(&self, text: &str) -> usize {
        if self.by_code_points {
            text.chars().count()
        } else {
            u16_len(text)
        }
    }
}

/// Whether the link's text is its address, which `sentence-length` skips.
fn is_url_string_link(src: &str, node: &SNode) -> bool {
    if node.ty != SType::Link {
        return false;
    }
    let text = StringSource::new(src, node, &|_| Replace::None);
    node.url.as_deref() == Some(text.as_str())
}

impl Rule for SentenceLength {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let lines = LineIndex::new(doc.src);
        for p in paragraphs(doc) {
            if doc.has_ancestor(p, &[Kind::BlockQuote]) {
                continue;
            }
            let children = &doc.nodes[p].children;
            if children.len() == 1 && doc.nodes[children[0]].kind == Kind::Link {
                continue;
            }
            for sentence in split(doc, p, &DEFAULT_SEPARATORS) {
                let mut node = sentence_node(doc, &sentence);
                if self.skip_url_string_link {
                    node.children.retain(|c| !is_url_string_link(doc.src, c));
                }
                // The package empties `Comment` nodes, but an HTML comment is not
                // one by the time it looks: its text counts.
                let source = StringSource::new(doc.src, &node, &|_| Replace::None);
                let actual = source.as_str();
                let mut skipped = actual.to_string();
                for re in &self.skip_patterns {
                    skipped = re.replace_all(&skipped, "").into_owned();
                }
                let (actual_len, len) = (self.len(actual), self.len(&skipped));
                if len > self.max {
                    let line = lines.position(doc.src, sentence.start).0;
                    let shown = if len == actual_len {
                        len.to_string()
                    } else {
                        format!("{len}, original:{actual_len}")
                    };
                    out.push(Violation {
                        index: sentence.start,
                        message: format!(
                            "Line {line} sentence length({shown}) exceeds the maximum sentence length of {}.\nOver {} characters.",
                            self.max,
                            len - self.max
                        ),
                        fix: None,
                    });
                }
            }
        }
    }
}

// --- max-comma ----------------------------------------------------------

/// `max-comma`: more than `max` commas (`,`) in a sentence.
pub(crate) struct MaxComma {
    name: String,
    max: usize,
}

impl MaxComma {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self {
            name,
            max: opt_count(options, "max", 4),
        }
    }
}

fn mask_code(n: &SNode) -> Replace {
    if n.ty == SType::Code {
        Replace::Mask('_')
    } else {
        Replace::None
    }
}

impl Rule for MaxComma {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    #[allow(clippy::expect_used, reason = "invariant: at least one comma")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for p in paragraphs(doc) {
            let para_start = doc.nodes[p].start;
            for sentence in split(doc, p, &DEFAULT_SEPARATORS) {
                let node = sentence_node(doc, &sentence);
                let source = StringSource::new(doc.src, &node, &mask_code);
                let value = source.as_str();
                if value.matches(',').count() <= self.max {
                    continue;
                }
                let last = value.rfind(',').expect("at least one comma");
                // The package adds the offset, which is relative to the
                // sentence, to the start of the paragraph.
                let offset = source.original_index_from_index(u16_len(&value[..last]), false);
                let index = offset.map_or(para_start, |units| {
                    para_start + byte_at_u16(&doc.src[para_start..], units)
                });
                out.push(Violation {
                    index,
                    message: format!(
                        "This sentence exceeds the maximum count of comma. Maximum is {}.",
                        self.max
                    ),
                    fix: None,
                });
            }
        }
    }
}

// --- max-ten ------------------------------------------------------------

/// `max-ten`: more than `max` commas (`、`) in a sentence.
pub(crate) struct MaxTen {
    name: String,
    max: usize,
    strict: bool,
    touten: String,
    separators: Vec<char>,
}

impl MaxTen {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        let kuten = opt_str(options, "kuten").unwrap_or("。");
        let mut separators = vec!['?', '!', '？', '！'];
        separators.extend(kuten.chars().take(1).filter(|_| kuten.chars().count() == 1));
        Self {
            name,
            max: options
                .and_then(|o| o.get("max"))
                .and_then(Value::as_u64)
                .map_or(3, |n| n as usize),
            strict: opt_bool(options, "strict").unwrap_or(false),
            touten: opt_str(options, "touten").unwrap_or("、").to_string(),
            separators,
        }
    }

    fn separator_surface(&self, surface: &str) -> bool {
        let mut chars = surface.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => self.separators.contains(&c),
            _ => false,
        }
    }
}

fn is_bracket(token: &Token) -> bool {
    (token.pos == "記号" && token.pos_detail_1.starts_with("括弧"))
        || token.surface_form == "("
        || token.surface_form == ")"
}

/// The neighbour of `index` that is not a bracket.
fn sibling(tokens: &[Token], index: usize, forward: bool) -> Option<&Token> {
    let mut i = index as isize;
    loop {
        i += if forward { 1 } else { -1 };
        let token = tokens.get(usize::try_from(i).ok()?)?;
        if !is_bracket(token) {
            return Some(token);
        }
    }
}

impl Rule for MaxTen {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    #[allow(clippy::expect_used, reason = "invariant: a counted comma")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        for p in paragraphs(doc) {
            if doc.has_ancestor(p, &[Kind::BlockQuote]) {
                continue;
            }
            for sentence in split(doc, p, &self.separators) {
                let node = sentence_node(doc, &sentence);
                let source = StringSource::new(doc.src, &node, &mask_code);
                let text = source.as_str();
                let tokens = morph.tokenize(text);
                let mut count = 0usize;
                let mut last: Option<&Token> = None;
                for (i, token) in tokens.iter().enumerate() {
                    if token.surface_form == self.touten {
                        let sandwiched =
                            match (sibling(&tokens, i, false), sibling(&tokens, i, true)) {
                                (Some(before), Some(after)) => {
                                    before.pos == "名詞" && after.pos == "名詞"
                                }
                                _ => false,
                            };
                        if !self.strict && sandwiched {
                            continue;
                        }
                        count += 1;
                        last = Some(token);
                    }
                    if self.separator_surface(&token.surface_form) {
                        count = 0;
                    }
                    if count > self.max {
                        let last = last.expect("a counted comma");
                        // `word_position` counts characters, and the package hands it
                        // to the map as if it counted UTF-16 units.
                        let units = source.original_index_from_index(last.word_position - 1, false);
                        if let Some(units) = units {
                            let index =
                                sentence.start + byte_at_u16(&doc.src[sentence.start..], units);
                            out.push(Violation {
                                index,
                                message: format!(
                                    "一つの文で\"{}\"を{}つ以上使用しています",
                                    self.touten,
                                    self.max + 1
                                ),
                                fix: None,
                            });
                        }
                        count = 0;
                    }
                }
            }
        }
    }
}

// --- no-unmatched-pair --------------------------------------------------

const PAIRS: [(&str, char, char); 13] = [
    ("double quote", '"', '"'),
    ("angled bracket[]", '[', ']'),
    ("round bracket()", '(', ')'),
    ("curly brace{}", '{', '}'),
    ("かぎ括弧「」", '「', '」'),
    ("丸括弧（）", '（', '）'),
    ("二重かぎ括弧『』", '『', '』'),
    ("波括弧｛｝", '｛', '｝'),
    ("角括弧［］", '［', '］'),
    ("重角括弧〚〛", '〚', '〛'),
    ("隅付き括弧【】", '【', '】'),
    ("double guillemet «»", '«', '»'),
    ("single guillemet ‹›", '‹', '›'),
];

/// `no-unmatched-pair`: a bracket or quote that is opened and not closed in
/// its sentence.
pub(crate) struct NoUnmatchedPair {
    name: String,
}

impl NoUnmatchedPair {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoUnmatchedPair {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for p in paragraphs(doc) {
            // The ranges of the nodes whose content is not looked at.
            let ignored: Vec<(usize, usize)> = doc
                .descendants(p)
                .into_iter()
                .map(|i| &doc.nodes[i])
                .filter(|n| {
                    matches!(
                        n.kind,
                        Kind::CodeBlock
                            | Kind::InlineCode
                            | Kind::Link
                            | Kind::Strong
                            | Kind::Emphasis
                            | Kind::BlockQuote
                    )
                })
                .map(|n| (n.start, n.end))
                .collect();
            for sentence in split(doc, p, &DEFAULT_SEPARATORS) {
                Self::check_sentence(doc, &sentence, &ignored, out);
            }
        }
    }
}

impl NoUnmatchedPair {
    fn check_sentence(
        doc: &Doc,
        sentence: &Sentence,
        ignored: &[(usize, usize)],
        out: &mut Vec<Violation>,
    ) {
        let raw = &doc.src[sentence.start..sentence.end];
        // (pair index, byte index just after the opening mark)
        let mut contexts: Vec<(usize, usize)> = Vec::new();
        for (offset, c) in raw.char_indices() {
            let at = sentence.start + offset;
            if ignored.iter().any(|&(s, e)| s <= at && at < e) {
                continue;
            }
            let Some(pair) = PAIRS.iter().position(|&(_, a, b)| a == c || b == c) else {
                continue;
            };
            if contexts.iter().any(|&(p, _)| p == pair) {
                if let Some(end) = PAIRS.iter().position(|&(_, _, b)| b == c)
                    && let Some(i) = contexts.iter().position(|&(p, _)| p == end)
                {
                    contexts.remove(i);
                }
            } else if let Some(start) = PAIRS.iter().position(|&(_, a, _)| a == c) {
                contexts.push((start, at + c.len_utf8()));
            }
        }
        for (pair, index) in contexts {
            let (key, start, end) = PAIRS[pair];
            out.push(Violation {
                index,
                message: format!(
                    "Cannot find a pairing character for {start}.\n                    \nYou should close this sentence with {end}.\nThis pair of marks is called {key}."
                ),
                fix: None,
            });
        }
    }
}
