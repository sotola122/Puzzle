//! Splitting a paragraph into sentences, as `sentence-splitter` 5.1.0 does
//! (`splitAST`), so that rules that work per sentence see the same units.
//!
//! The scanner follows the package's: it walks the raw text of the paragraph,
//! passes inline nodes other than plain text through as they are, and closes
//! a sentence at a separator character unless the separator is inside a pair
//! of brackets or quotes, or belongs to an English abbreviation.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::doc::{Doc, Kind};
use crate::sentence_english::{ABBREVIATIONS, EXCLAMATION_WORDS, PREPOSITIVE_ABBREVIATIONS};

/// What `splitAST` is given as separators when a rule does not set any.
pub(crate) const DEFAULT_SEPARATORS: [char; 7] = ['.', '．', '。', '?', '!', '？', '！'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SentChild {
    Str {
        start: usize,
        end: usize,
    },
    WhiteSpace {
        start: usize,
        end: usize,
    },
    Punctuation {
        start: usize,
        end: usize,
    },
    /// An inline node of the document that is not plain text.
    Node(usize),
}

/// A sentence. Offsets are bytes of the whole source.
#[derive(Debug, Clone)]
pub(crate) struct Sentence {
    pub start: usize,
    pub end: usize,
    pub children: Vec<SentChild>,
}

const WHITE_SPACE: u8 = 1;
const NEW_LINE: u8 = 2;
const CJK: u8 = 4;
const PAIR_MARK: u8 = 8;
const UPPERCASE: u8 = 32;
const WORD_BOUNDARY: u8 = WHITE_SPACE | CJK;

const PAIR_MARKS: [(char, char); 12] = [
    ('"', '"'),
    ('[', ']'),
    ('(', ')'),
    ('{', '}'),
    ('「', '」'),
    ('（', '）'),
    ('『', '』'),
    ('｛', '｝'),
    ('［', '］'),
    ('〚', '〛'),
    ('【', '】'),
    ('《', '》'),
];

/// JavaScript's `\s`.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// Character classes of the basic multilingual plane. A character outside it
/// has no class, as the package reads UTF-16 units and a surrogate has none.
static TABLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let cjk = crate::static_regex("^[\\p{Han}\\p{Hiragana}\\p{Katakana}\\p{Hangul}]$");
    let upper = crate::static_regex("^\\p{Lu}$");
    let mut table = vec![0u8; 0x10000];
    let mut buf = [0u8; 4];
    for (code, flags) in table.iter_mut().enumerate() {
        let Some(c) = char::from_u32(code as u32) else {
            continue;
        };
        if is_js_space(c) {
            *flags |= WHITE_SPACE;
        }
        if c == '\r' || c == '\n' {
            *flags |= NEW_LINE;
        }
        let s: &str = c.encode_utf8(&mut buf);
        if cjk.is_match(s) {
            *flags |= CJK;
        }
        if upper.is_match(s) {
            *flags |= UPPERCASE;
        }
        if PAIR_MARKS.iter().any(|&(a, b)| a == c || b == c) {
            *flags |= PAIR_MARK;
        }
    }
    table
});

const EXCLAMATION_WORD: u8 = 1;
const PREPOSITIVE_ABBREVIATION: u8 = 2;
const ABBREVIATION: u8 = 4;

static ABBREVIATION_INDEX: LazyLock<HashMap<String, u8>> = LazyLock::new(|| {
    let mut words: HashMap<String, u8> = HashMap::new();
    for (list, flag) in [
        (EXCLAMATION_WORDS, EXCLAMATION_WORD),
        (PREPOSITIVE_ABBREVIATIONS, PREPOSITIVE_ABBREVIATION),
        (ABBREVIATIONS, ABBREVIATION),
    ] {
        for word in list {
            *words.entry(word.to_lowercase()).or_insert(0) |= flag;
        }
    }
    words
});

fn is_upper_astral(c: char) -> bool {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| crate::static_regex("^\\p{Lu}$"));
    RE.is_match(c.encode_utf8(&mut [0; 4]))
}

struct Scan<'a> {
    chars: &'a [char],
    separators: &'a [char],
    abbreviation_end: usize,
}

impl Scan<'_> {
    fn n(&self) -> usize {
        self.chars.len()
    }

    fn class(c: char) -> u8 {
        TABLE.get(c as usize).copied().unwrap_or(0)
    }

    fn flags_at(&self, i: usize) -> u8 {
        Self::class(self.chars[i])
    }

    fn is_separator_char(&self, c: char) -> bool {
        (c as u32) < 0x10000 && self.separators.contains(&c)
    }

    /// The `isSeparator` test at `i`, without the pair mark and abbreviation
    /// conditions.
    fn period_needs_space_ok(&self, i: usize) -> bool {
        self.chars[i] != '.' || i + 1 >= self.n() || self.flags_at(i + 1) & WHITE_SPACE != 0
    }

    fn is_capitalized_word_at(&self, start: usize) -> bool {
        if start >= self.n() {
            return false;
        }
        let c = self.chars[start];
        if (c as u32) >= 0x10000 {
            return is_upper_astral(c);
        }
        Self::class(c) & UPPERCASE != 0
    }

    fn find_prev_word_start(&self, index: usize) -> usize {
        let mut i = index as isize - 1;
        while i >= 0 && self.flags_at(i as usize) & WHITE_SPACE != 0 {
            i -= 1;
        }
        while i >= 0 && self.flags_at(i as usize) & WHITE_SPACE == 0 {
            i -= 1;
        }
        (i + 1) as usize
    }

    fn is_word_end_with_terminal_at(&self, start: usize) -> bool {
        let mut end = start;
        while end < self.n() && self.flags_at(end) & WORD_BOUNDARY == 0 {
            end += 1;
        }
        if end == start {
            return false;
        }
        matches!(self.chars[end - 1], '.' | '!' | '?')
    }

    fn is_line_start(&self, index: usize) -> bool {
        let mut i = index;
        while i > 0 {
            i -= 1;
            let c = self.chars[i];
            if c == '\n' {
                return true;
            }
            if Self::class(c) & WHITE_SPACE == 0 {
                return false;
            }
        }
        true
    }

    fn is_multi_period_word(&self, start: usize, end: usize) -> bool {
        let len = end - start;
        if len < 6 || !len.is_multiple_of(2) {
            return false;
        }
        (start..end)
            .step_by(2)
            .all(|i| self.chars[i].is_ascii_alphabetic() && self.chars.get(i + 1) == Some(&'.'))
    }

    fn is_number_period_word(&self, start: usize, end: usize) -> bool {
        if end - start < 2 || self.chars[end - 1] != '.' {
            return false;
        }
        (start..end - 1).all(|i| self.chars[i].is_ascii_digit())
    }

    fn is_uppercase_period_word(&self, start: usize, end: usize) -> bool {
        let c = self.chars[start];
        let upper = if (c as u32) >= 0x10000 {
            is_upper_astral(c)
        } else {
            Self::class(c) & UPPERCASE != 0
        };
        upper && start + 1 < end && self.chars[start + 1] == '.'
    }

    /// The end of the word at `start` if a separator in it does not end a
    /// sentence (an abbreviation), else `None`.
    fn find_abbreviation_end(&self, start: usize) -> Option<usize> {
        let mut end = start;
        while end < self.n() && self.flags_at(end) & WORD_BOUNDARY == 0 {
            end += 1;
        }
        if self.is_multi_period_word(start, end) && !self.is_capitalized_word_at(end + 1) {
            return Some(end);
        }
        let word: String = self.chars[start..end].iter().collect();
        let flags = ABBREVIATION_INDEX
            .get(&word.to_lowercase())
            .copied()
            .unwrap_or(0);
        if flags & (EXCLAMATION_WORD | PREPOSITIVE_ABBREVIATION) != 0 {
            return Some(end);
        }
        if self.is_number_period_word(start, end) {
            let is_list_index = self.is_line_start(start)
                || self.is_word_end_with_terminal_at(self.find_prev_word_start(start))
                || !self.is_capitalized_word_at(end + 1);
            return is_list_index.then_some(end);
        }
        let is_matched = flags & ABBREVIATION != 0;
        let is_upper_period = self.is_uppercase_period_word(start, end);
        if !is_matched && !is_upper_period {
            return None;
        }
        let next_cap = self.is_capitalized_word_at(end + 1);
        if is_upper_period
            && next_cap
            && self.is_capitalized_word_at(self.find_prev_word_start(start))
        {
            return Some(end);
        }
        if is_matched && !next_cap {
            return Some(end);
        }
        None
    }
}

enum Tok {
    Str(usize, usize),
    White(usize, usize),
    Punct(usize, usize),
    Node(usize),
    Open,
    Close(usize),
}

struct Child {
    /// Character indexes of the text.
    start: usize,
    end: usize,
    is_str: bool,
    is_break: bool,
    node: usize,
}

/// Splits the paragraph `paragraph` into sentences. `separators` are the
/// characters that end a sentence (BMP characters only).
pub(crate) fn split(doc: &Doc, paragraph: usize, separators: &[char]) -> Vec<Sentence> {
    let par = &doc.nodes[paragraph];
    let text = doc.raw(paragraph);
    let base = par.start;
    let chars: Vec<char> = text.chars().collect();
    let mut byte_of: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    byte_of.push(text.len());
    let char_at_byte = |b: usize| byte_of.partition_point(|&x| x < b);

    let children: Vec<Child> = par
        .children
        .iter()
        .map(|&c| {
            let node = &doc.nodes[c];
            Child {
                start: char_at_byte(node.start.saturating_sub(base)),
                end: char_at_byte(node.end.saturating_sub(base)),
                is_str: node.kind == Kind::Text,
                is_break: node.kind == Kind::Break,
                node: c,
            }
        })
        .collect();

    let mut scan = Scan {
        chars: &chars,
        separators,
        abbreviation_end: 0,
    };
    let tokens = scan_tokens(&mut scan, &children);

    // Build the sentences.
    let mut sentences = Vec::new();
    let mut current: Option<Vec<SentChild>> = None;
    for token in tokens {
        match token {
            Tok::Open => current = Some(Vec::new()),
            Tok::Str(s, e) | Tok::White(s, e) | Tok::Punct(s, e) => {
                let (start, end) = (base + byte_of[s], base + byte_of[e]);
                let child = match token {
                    Tok::Str(..) => SentChild::Str { start, end },
                    Tok::White(..) => SentChild::WhiteSpace { start, end },
                    _ => SentChild::Punctuation { start, end },
                };
                if let Some(cur) = current.as_mut() {
                    cur.push(child);
                }
            }
            Tok::Node(i) => {
                if let Some(cur) = current.as_mut() {
                    cur.push(SentChild::Node(children[i].node));
                }
            }
            Tok::Close(end) => {
                if let Some(cur) = current.take() {
                    let start = match cur.first() {
                        Some(
                            SentChild::Str { start, .. }
                            | SentChild::WhiteSpace { start, .. }
                            | SentChild::Punctuation { start, .. },
                        ) => *start,
                        Some(SentChild::Node(n)) => doc.nodes[*n].start,
                        None => continue,
                    };
                    sentences.push(Sentence {
                        start,
                        end: base + byte_of[end],
                        children: cur,
                    });
                }
            }
        }
    }
    sentences
}

fn scan_tokens(s: &mut Scan, children: &[Child]) -> Vec<Tok> {
    let n = s.n();
    let mut out = Vec::new();
    // Pair mark stack: (id, index).
    let mut opened: Vec<usize> = Vec::new();
    let mut index = children.first().map_or(0, |c| c.start);
    let mut sentence_opened = false;

    macro_rules! separator_at {
        ($i:expr) => {{
            let i = $i;
            s.is_separator_char(s.chars[i])
                && opened.is_empty()
                && i >= s.abbreviation_end
                && s.period_needs_space_ok(i)
        }};
    }
    // The condition that continues a run of separators.
    macro_rules! separator_continues {
        ($i:expr) => {{
            let i = $i;
            s.is_separator_char(s.chars[i]) && s.period_needs_space_ok(i)
        }};
    }

    while index < n {
        let mut limit = n;
        // The child that contains `index`: the last one, as ranges may overlap.
        let found = children
            .iter()
            .enumerate()
            .rev()
            .find(|(_, c)| c.start <= index && index < c.end);
        let Some((child_index, child)) = found else {
            break;
        };
        if !child.is_str {
            if !sentence_opened && !child.is_break {
                out.push(Tok::Open);
                sentence_opened = true;
            }
            out.push(Tok::Node(child_index));
            index += child.end - child.start;
            continue;
        }
        limit = limit.min(child.end);

        let start = index;
        let mut code = s.chars[index];
        let mut flags = Scan::class(code);
        // Space without a new line.
        if flags & (WHITE_SPACE | NEW_LINE) == WHITE_SPACE {
            index += 1;
            while index < n && s.flags_at(index) & (WHITE_SPACE | NEW_LINE) == WHITE_SPACE {
                index += 1;
            }
            out.push(Tok::White(start, index));
            continue;
        }
        let is_separator = separator_at!(index);
        // Node mode tests the separator before the new line.
        if flags & NEW_LINE != 0 && !is_separator {
            index += 1;
            while index < n && s.flags_at(index) & NEW_LINE != 0 {
                index += 1;
            }
            out.push(Tok::White(start, index));
            continue;
        }
        if is_separator {
            let mut white_only = true;
            loop {
                if flags & WHITE_SPACE == 0 {
                    white_only = false;
                }
                index += 1;
                if index >= n {
                    break;
                }
                code = s.chars[index];
                flags = Scan::class(code);
                if !separator_continues!(index) {
                    break;
                }
            }
            if !white_only {
                out.push(Tok::Punct(start, index));
            }
            if sentence_opened {
                out.push(Tok::Close(index));
                sentence_opened = false;
            }
            continue;
        }

        // Anything else is Str, up to a new line, a separator or the end of
        // the Str node.
        if !sentence_opened {
            out.push(Tok::Open);
            sentence_opened = true;
        }
        let mut prev_word_boundary = index == 0 || s.flags_at(index - 1) & WORD_BOUNDARY != 0;
        loop {
            if flags == 0 && !prev_word_boundary {
                // A plain character inside a word.
            } else {
                if prev_word_boundary
                    && flags & WORD_BOUNDARY == 0
                    && index >= s.abbreviation_end
                    && let Some(end) = s.find_abbreviation_end(index)
                {
                    s.abbreviation_end = end;
                }
                if flags & PAIR_MARK != 0 {
                    mark_pair(&mut opened, code);
                }
                prev_word_boundary = flags & WORD_BOUNDARY != 0;
            }
            index += 1;
            if index >= limit {
                break;
            }
            code = s.chars[index];
            flags = Scan::class(code);
            if s.is_separator_char(code) || flags & NEW_LINE != 0 {
                if flags & NEW_LINE != 0 {
                    break;
                }
                if opened.is_empty()
                    && index >= s.abbreviation_end
                    && s.period_needs_space_ok(index)
                {
                    break;
                }
            }
        }
        out.push(Tok::Str(start, index));
    }
    // Text that is not ended with a separator: the rest of the spaces belong
    // to the sentence, but are not a node.
    while index < n && s.flags_at(index) & (WHITE_SPACE | NEW_LINE) == WHITE_SPACE {
        index += 1;
    }
    if sentence_opened {
        out.push(Tok::Close(index));
    }
    out
}

/// Pair marks. A separator inside a pair is not a separator. The same pair is
/// not nested.
fn mark_pair(opened: &mut Vec<usize>, code: char) {
    let id = PAIR_MARKS
        .iter()
        .position(|&(a, _)| a == code)
        .or_else(|| PAIR_MARKS.iter().position(|&(_, b)| b == code));
    let Some(id) = id else { return };
    match opened.iter().rposition(|&o| o == id) {
        None => {
            if PAIR_MARKS[id].0 == code {
                opened.push(id);
            }
        }
        Some(i) => {
            if PAIR_MARKS[id].1 == code {
                opened.remove(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentences(src: &str, separators: &[char]) -> Vec<String> {
        let doc = Doc::parse(src);
        let paragraph = doc
            .nodes
            .iter()
            .position(|n| n.kind == Kind::Paragraph)
            .expect("a paragraph");
        split(&doc, paragraph, separators)
            .iter()
            .map(|s| src[s.start..s.end].to_string())
            .collect()
    }

    #[test]
    fn splits_at_japanese_and_english_separators() {
        assert_eq!(
            sentences("これは文です。次の文！ And one. Two? ", &DEFAULT_SEPARATORS),
            ["これは文です。", "次の文！", "And one.", "Two?"]
        );
    }

    #[test]
    fn a_separator_inside_brackets_does_not_split() {
        assert_eq!(
            sentences("彼は「行く。待て」と言った。次です。", &DEFAULT_SEPARATORS),
            ["彼は「行く。待て」と言った。", "次です。"]
        );
    }

    #[test]
    fn english_abbreviations_and_numbers_do_not_split() {
        assert_eq!(
            sentences(
                "Mr. Fuji came. Version 1.23 is out. e.g. this.",
                &DEFAULT_SEPARATORS
            ),
            ["Mr. Fuji came.", "Version 1.23 is out.", "e.g. this."]
        );
    }

    #[test]
    fn inline_nodes_stay_in_the_sentence_and_hide_their_separators() {
        assert_eq!(
            sentences("`a。b`と[リンク。](x)です。次。", &DEFAULT_SEPARATORS),
            ["`a。b`と[リンク。](x)です。", "次。"]
        );
    }

    #[test]
    fn custom_separators_replace_the_default() {
        // `max-ten` does not split at a full stop.
        assert_eq!(
            sentences("A. B。C", &['。', '？', '！', '?', '!']),
            ["A. B。", "C"]
        );
    }

    #[test]
    fn sentence_ranges_are_byte_offsets_into_the_source() {
        let src = "前置き\n\nあいう。えお。";
        let doc = Doc::parse(src);
        let paragraph = doc
            .nodes
            .iter()
            .rposition(|n| n.kind == Kind::Paragraph)
            .unwrap();
        let found = split(&doc, paragraph, &DEFAULT_SEPARATORS);
        assert_eq!(&src[found[1].start..found[1].end], "えお。");
    }
}
