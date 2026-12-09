//! More rules of `textlint-rule-preset-ja-technical-writing` 12.0.2:
//! `ja-no-mixed-period`, `arabic-kanji-numbers` (rule 2.2.2 of the JTF style
//! preset), `ja-no-weak-phrase`, `ja-no-abusage` and `ja-no-redundant-expression`.

use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use serde_json::{Map, Value};

use super::morpheme_dict::{self, Entry, Match, replace_all};
use super::prh::Prh;
use super::tw_chars::{opt_bool, opt_str, opt_strings};
use super::{Ctx, Rule, Violation};
use crate::doc::Kind;
use crate::fixer::Fix;
use crate::jsre;
use crate::morph::Token;
use crate::strsrc::{Replace, StringSource, paragraph_node};
use crate::text::{byte_at_u16, u16_len};

// --- ja-no-mixed-period -------------------------------------------------

/// `ja-no-mixed-period`: a paragraph that does not end with a full stop.
pub(crate) struct NoMixedPeriod {
    name: String,
    prefer: String,
    allow: Vec<String>,
    allow_emoji: bool,
    force_append: bool,
    check_footnote: bool,
    japanese: Regex,
}

impl NoMixedPeriod {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        let prefer = opt_str(options, "periodMark")
            .filter(|s| !s.is_empty())
            .unwrap_or("。")
            .to_string();
        let mut allow = opt_strings(options, "allowPeriodMarks").unwrap_or_default();
        allow.push(prefer.clone());
        Self {
            name,
            prefer,
            allow,
            allow_emoji: opt_bool(options, "allowEmojiAtEnd").unwrap_or(false),
            force_append: opt_bool(options, "forceAppendPeriod").unwrap_or(false),
            check_footnote: opt_bool(options, "checkFootnote").unwrap_or(false),
            japanese: crate::static_regex(
                "[々〇〻\\u{3400}-\\u{4DBF}\\u{4E00}-\\u{9FFF}\\u{F900}-\\u{FAFF}\\u{20000}-\\u{2FFFF}ぁ-んァ-ヶ]",
            ),
        }
    }
}

fn is_js_space_char(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

impl Rule for NoMixedPeriod {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let mut ignored = vec![
            Kind::ListItem,
            Kind::Link,
            Kind::InlineCode,
            Kind::Image,
            Kind::BlockQuote,
            Kind::Emphasis,
        ];
        if !self.check_footnote {
            ignored.extend([Kind::Definition, Kind::FootnoteDefinition]);
        }
        for (p, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Paragraph || doc.has_ancestor(p, &ignored) {
                continue;
            }
            let Some(&last) = node.children.last() else {
                continue;
            };
            let last_node = &doc.nodes[last];
            if last_node.kind != Kind::Text {
                continue;
            }
            let text = doc.slice(last_node);
            if text.is_empty() || !self.japanese.is_match(text) {
                continue;
            }
            // `check-ends-with-period`
            let characters: Vec<char> = text.chars().collect();
            let last_index = characters.len() - 1;
            let last_char = characters[last_index];
            let (valid, mark, index): (bool, String, usize);
            if is_js_space_char(last_char) {
                let trailing = characters
                    .iter()
                    .rev()
                    .take_while(|c| is_js_space_char(**c))
                    .count();
                valid = false;
                mark = characters[characters.len() - trailing..].iter().collect();
                index = last_index - (trailing - 1);
            } else if matches!(
                last_char,
                '!' | '?' | '！' | '？' | ')' | '）' | '」' | '』'
            ) || (self.allow_emoji && is_emoji(last_char))
            {
                valid = true;
                mark = last_char.to_string();
                index = last_index;
            } else if let Some(m) = self.allow.iter().find(|m| text.ends_with(m.as_str())) {
                valid = true;
                mark = m.clone();
                index = characters.len() - m.chars().count();
            } else {
                valid = false;
                mark = last_char.to_string();
                index = last_index;
            }
            if valid {
                continue;
            }
            let at = |i: usize| last_node.start + byte_at_u16(text, i);
            let prefer = &self.prefer;
            if mark.chars().next().is_some_and(is_js_space_char) {
                out.push(Violation {
                    index: at(index),
                    message: format!(
                        "文末が\"{prefer}\"で終わっていません。\n理由: 末尾の不要な空白が句点の代わりになっていません\n修正: 空白を削除してください"
                    ),
                    fix: Some(Fix {
                        start: at(index),
                        end: at(index + mark.chars().count()),
                        text: String::new(),
                    }),
                });
            } else if mark == "。" || mark == "." {
                out.push(Violation {
                    index: at(index),
                    message: format!(
                        "文末が\"{prefer}\"で終わっていません。\n理由: 日本語文章では\"{prefer}\"を使用します\n修正: \"{mark}\"を\"{prefer}\"に置き換えてください"
                    ),
                    fix: Some(Fix {
                        start: at(index),
                        end: at(index + prefer.chars().count()),
                        text: prefer.clone(),
                    }),
                });
            } else {
                let message = format!(
                    "文末が\"{prefer}\"で終わっていません。\n理由: 句点は文の境界を明確にし、読み手の理解を助けます\n修正: 適切な文末表現で文を完結させ、句点を追加してください\n例: 「〜です{prefer}」「〜ます{prefer}」「〜でした{prefer}」など"
                );
                let fix = self.force_append.then(|| Fix {
                    start: at(index + 1),
                    end: at(index + 1),
                    text: prefer.clone(),
                });
                out.push(Violation {
                    index: at(index),
                    message,
                    fix,
                });
            }
        }
    }
}

/// An approximation of `emoji-regex` for one character.
fn is_emoji(c: char) -> bool {
    static RE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| crate::static_regex("^\\p{Extended_Pictographic}$"));
    RE.is_match(c.encode_utf8(&mut [0; 4]))
}

// --- arabic-kanji-numbers -----------------------------------------------

const KANJI_DIGITS: &str = "一二三四五六七八九十壱弐参拾百〇";

/// `japanese-numerals-to-number`. `None` for a sequence the package rejects.
fn kanji_to_number(text: &str) -> Option<u128> {
    fn digit(c: char) -> Option<u128> {
        Some(match c {
            '〇' => 0,
            '一' | '壱' => 1,
            '二' | '弐' => 2,
            '三' | '参' => 3,
            '四' => 4,
            '五' => 5,
            '六' => 6,
            '七' => 7,
            '八' => 8,
            '九' => 9,
            _ => return None,
        })
    }
    fn place(c: char) -> Option<u32> {
        match c {
            '十' | '拾' => Some(1),
            '百' => Some(2),
            '千' => Some(3),
            _ => None,
        }
    }
    fn myriad(c: char) -> Option<u32> {
        match c {
            '万' => Some(4),
            '億' => Some(8),
            '兆' => Some(12),
            _ => None,
        }
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() == 1 && digit(chars[0]) == Some(0) {
        return Some(0);
    }
    // Split at the myriad names, from the right.
    let mut groups: Vec<(u32, Vec<char>)> = Vec::new(); // (exponent, characters in reading order)
    let mut exp = 0u32;
    let mut seq: Vec<char> = Vec::new();
    for &c in chars.iter().rev() {
        if let Some(e) = myriad(c) {
            groups.push((exp, std::mem::take(&mut seq)));
            exp = e;
        } else {
            seq.insert(0, c);
        }
    }
    groups.push((exp, seq));
    // Values in the order the package produces them (low to high).
    let mut values: Vec<u128> = Vec::new();
    for (exp, seq) in groups {
        if exp > 0 && seq.is_empty() {
            return None;
        }
        // subseqToNumbers: reduce from the right.
        let mut sub_values: Vec<u128> = Vec::new();
        let mut current_seq: Vec<u128> = Vec::new();
        let mut current_exp = 0u32;
        let mut current_place: Option<char> = None;
        let mut places: Vec<char> = Vec::new();
        let flush = |sub_values: &mut Vec<u128>,
                     current_seq: &mut Vec<u128>,
                     current_place: Option<char>|
         -> Option<()> {
            match current_place.and_then(place) {
                None => {
                    // positional notation or the place of 一
                    if current_seq.last() == Some(&0) {
                        return None;
                    }
                    sub_values.extend(current_seq.iter());
                }
                Some(e) => {
                    let for_place: Vec<u128> = if current_seq.is_empty() {
                        vec![10u128.pow(e)]
                    } else {
                        current_seq.clone()
                    };
                    if for_place.len() != 1 || for_place[0] == 0 {
                        return None;
                    }
                    sub_values.extend(for_place);
                }
            }
            Some(())
        };
        for &c in seq.iter().rev() {
            if let Some(e) = place(c) {
                if places.contains(&c) {
                    return None;
                }
                flush(&mut sub_values, &mut current_seq, current_place)?;
                current_seq = Vec::new();
                current_exp = e;
                current_place = Some(c);
                places.push(c);
            } else {
                let d = digit(c)?;
                if c == '一' && matches!(current_place, Some('十' | '百')) {
                    return None;
                }
                current_seq.push(d * 10u128.pow(current_exp));
                current_exp += 1;
            }
        }
        flush(&mut sub_values, &mut current_seq, current_place)?;
        values.extend(sub_values.into_iter().map(|n| n * 10u128.pow(exp)));
    }
    let mut sum = 0u128;
    let mut prev = 0u128;
    for n in values {
        if n == 0 {
            continue;
        }
        if prev >= n {
            return None;
        }
        sum += n;
        prev = n;
    }
    Some(sum)
}

/// `_num2ja` without the options the rule uses (`with_arabic: false`).
fn number_to_kanji(num: &str) -> String {
    const ZERO_TO_NINE: [&str; 10] = ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    const TEN_TO_THOU: [&str; 4] = ["", "十", "百", "千"];
    const SUFFIXES: [&str; 18] = [
        "",
        "万",
        "億",
        "兆",
        "京",
        "垓",
        "禾予",
        "穣",
        "溝",
        "澗",
        "正",
        "載,",
        "極",
        "恒河沙",
        "阿僧祇",
        "那由他",
        "不可思議",
        "無量大数",
    ];
    let num: String = num.chars().filter(|c| *c != ',').collect();
    let digits: String = num.chars().take_while(char::is_ascii_digit).collect();
    let fraction = num
        .strip_prefix(digits.as_str())
        .and_then(|rest| rest.strip_prefix('.'))
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .filter(|f| !f.is_empty());
    let bytes: Vec<u8> = digits.bytes().collect();
    let mut shins: Vec<&[u8]> = Vec::new();
    let mut i = bytes.len();
    while i > 0 {
        shins.push(&bytes[i.saturating_sub(4)..i]);
        i = i.saturating_sub(4);
    }
    if shins.len() >= 18 {
        return SUFFIXES[17].to_string();
    }
    let mut integer = String::new();
    let mut suffix = 0;
    for shin in shins {
        if shin == b"0000" {
            suffix += 1;
            continue;
        }
        let mut sens = String::new();
        for (keta, d) in shin.iter().rev().map(|b| (b - b'0') as usize).enumerate() {
            let suuji = if d == 1 && keta > 0 {
                ""
            } else {
                ZERO_TO_NINE[d]
            };
            if d != 0 {
                sens = format!("{suuji}{}{sens}", TEN_TO_THOU[keta]);
            }
        }
        integer = format!("{sens}{}{integer}", SUFFIXES[suffix]);
        suffix += 1;
    }
    let mut result = if integer.is_empty() {
        "零".to_string()
    } else {
        integer
    };
    if let Some(f) = fraction {
        result.push('点');
        result.push_str(&f);
    }
    result
}

/// What a pattern of rule 2.2.2 converts its captured number to.
#[derive(Clone, Copy)]
enum Direction {
    /// Kanji numerals to Arabic ones.
    ToNumber,
    /// Arabic numerals to kanji.
    ToKanji,
}

struct NumberPattern {
    re: FancyRegex,
    direction: Direction,
    /// If one of these matches the text, the pattern does not report.
    ignore: Vec<FancyRegex>,
}

/// `arabic-kanji-numbers`: Arabic numerals for counts, kanji numerals in
/// set phrases (JTF style guide 2.2.2).
pub(crate) struct ArabicKanjiNumbers {
    name: String,
    candidate: Regex,
    patterns: Vec<NumberPattern>,
}

impl ArabicKanjiNumbers {
    #[allow(clippy::expect_used, reason = "invariant: static pattern")]
    pub(crate) fn new(name: String) -> Self {
        let k = KANJI_DIGITS;
        let re = |s: &str| FancyRegex::new(s).expect("static pattern");
        let to_number = |p: String, ignore: &[&str]| NumberPattern {
            re: re(&p),
            direction: Direction::ToNumber,
            ignore: ignore.iter().map(|s| re(s)).collect(),
        };
        let to_kanji = |p: &str| NumberPattern {
            re: re(p),
            direction: Direction::ToKanji,
            ignore: Vec::new(),
        };
        let patterns = vec![
            to_number(
                format!("([{k}]+)[兆億万]"),
                &[&format!("(数|何)([{k}]+)[兆億万]")],
            ),
            to_number(
                format!("([{k}]+)つ"),
                &[
                    "[一二三四五六七八九]つ(返事|子|ひとつ|星|編|葉|橋|と[無な]い|に一つ)",
                    "(ただ|唯|[女男]手|穴|瓜|馬鹿の)[一二]つ",
                ],
            ),
            to_number(format!("([{k}]+)回"), &[]),
            to_number(format!("([{k}]+)か月"), &[]),
            to_number(format!("([{k}]+)番目"), &[]),
            to_number(format!("([{k}]+)進法"), &[]),
            to_number(format!("([{k}]+)次元"), &[]),
            to_number(format!("第([{k}]+)章"), &[]),
            to_number(format!("第([{k}]+)節"), &[]),
            to_kanji("世界(1)"),
            to_kanji("(1)時的"),
            to_kanji("(1)部分"),
            to_kanji("第(3)者"),
            to_kanji("[^\\d](1)種(?!類)"),
            to_kanji("(1)部の"),
            to_kanji("(1)番に"),
            to_kanji("数(10+)倍"),
            to_kanji("数(10+)[兆億万]"),
            to_kanji("数(10+)年"),
            to_kanji("([0-9]+)次関数"),
            to_kanji("(5)大陸"),
        ];
        Self {
            name,
            candidate: crate::static_regex(
                "[一二三四五六七八九十壱弐参拾百〇][兆億万つ回か番進次章節]|[0-9][時部者種番倍兆億万年次大]|世界1",
            ),
            patterns,
        }
    }
}

impl Rule for ArabicKanjiNumbers {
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
            let text = doc.slice(node);
            if !self.candidate.is_match(text) {
                continue;
            }
            for pattern in &self.patterns {
                // Only the first match counts, as the package runs `exec` once.
                let Ok(Some(caps)) = pattern.re.captures(text) else {
                    continue;
                };
                if pattern
                    .ignore
                    .iter()
                    .any(|p| p.is_match(text).unwrap_or(false))
                {
                    continue;
                }
                let whole = crate::fancy_group(&caps, 0);
                let Some(number) = caps.get(1) else { continue };
                let matched = whole.as_str();
                // `all.replace(match, converted)` within the matched text.
                let converted = match pattern.direction {
                    Direction::ToNumber => match kanji_to_number(number.as_str()) {
                        Some(n) => n.to_string(),
                        // The package throws on a sequence it cannot read.
                        None => continue,
                    },
                    Direction::ToKanji => number_to_kanji(number.as_str()),
                };
                let expected = matched.replacen(number.as_str(), &converted, 1);
                let message = match pattern.direction {
                    Direction::ToNumber => format!(
                        "{matched} => {expected}\n数量を表現し、数を数えられるものは算用数字を使用します。任意の数に置き換えても通用する語句がこれに該当します。"
                    ),
                    Direction::ToKanji => format!(
                        "{matched} => {expected}\n慣用的表現、熟語、概数、固有名詞、副詞など、漢数字を使用することが一般的な語句では漢数字を使います。"
                    ),
                };
                let (start, end) = (node.start + whole.start(), node.start + whole.end());
                out.push(Violation {
                    index: start,
                    message,
                    fix: Some(Fix {
                        start,
                        end,
                        text: expected,
                    }),
                });
            }
        }
    }
}

// --- ja-no-weak-phrase --------------------------------------------------

/// `ja-no-weak-phrase`: "かもしれない", "と思う" and the like.
pub(crate) struct NoWeakPhrase {
    name: String,
    entries: Vec<Entry>,
}

impl NoWeakPhrase {
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            entries: morpheme_dict::parse(include_str!("../data/weak-phrase.json")),
        }
    }
}

impl Rule for NoWeakPhrase {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        for node in doc.nodes.iter().filter(|n| n.kind == Kind::Text) {
            let text = doc.slice(node);
            let tokens = morph.tokenize(text);
            for m in morpheme_dict::match_all(&self.entries, &tokens) {
                let first = &tokens[m.tokens[0]];
                out.push(Violation {
                    index: node.start + byte_at_u16(text, first.word_position.saturating_sub(1)),
                    message: self.entries[m.entry].message.clone(),
                    fix: None,
                });
            }
        }
    }
}

// --- ja-no-abusage ------------------------------------------------------

/// `ja-no-abusage`: common misuses of words, found by morphemes and by a
/// bundled prh dictionary.
pub(crate) struct NoAbusage {
    name: String,
    entries: Vec<Entry>,
    prh: Prh,
}

impl NoAbusage {
    pub(crate) fn new(name: String) -> Result<Self, String> {
        let mut options = Map::new();
        options.insert(
            "ruleContents".into(),
            Value::Array(vec![Value::String(
                include_str!("../data/abusage-prh.yml").to_string(),
            )]),
        );
        Ok(Self {
            entries: morpheme_dict::parse(include_str!("../data/abusage.json")),
            prh: Prh::new(name.clone(), &[], Some(&options))?,
            name,
        })
    }
}

/// `replaceWithCaptureTokens` of `morpheme-match-textlint`.
fn replace_captures(text: &str, entry: &Entry, tokens: &[Token], m: &Match) -> String {
    let mut result = text.to_string();
    for (index, expected) in entry.tokens.iter().enumerate() {
        let Some(capture) = &expected.capture else {
            continue;
        };
        let Some(&actual) = m.tokens.get(index) else {
            continue;
        };
        result = replace_all(&result, Some(capture), &tokens[actual].surface_form);
    }
    result
}

impl Rule for NoAbusage {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    #[allow(clippy::expect_used, reason = "invariant: a match has tokens")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        self.prh.check(ctx, out);
        for node in doc.nodes.iter().filter(|n| n.kind == Kind::Text) {
            let text = doc.slice(node);
            let tokens = morph.tokenize(text);
            for m in morpheme_dict::match_all(&self.entries, &tokens) {
                let entry = &self.entries[m.entry];
                let first = &tokens[m.tokens[0]];
                let last = &tokens[*m.tokens.last().expect("a match has tokens")];
                let first_index = first.word_position.saturating_sub(1);
                let last_index = last.word_position.saturating_sub(1);
                let start = node.start + byte_at_u16(text, first_index);
                let end = node.start + byte_at_u16(text, last_index) + last.surface_form.len();
                let message = replace_captures(&entry.message, entry, &tokens, &m);
                let fix = entry.expected.as_ref().map(|expected| Fix {
                    start,
                    end,
                    text: replace_captures(expected, entry, &tokens, &m),
                });
                out.push(Violation {
                    index: start,
                    message,
                    fix,
                });
            }
        }
    }
}

// --- ja-no-redundant-expression -----------------------------------------

/// `ja-no-redundant-expression`: wordy phrases such as "することができる".
pub(crate) struct NoRedundantExpression {
    name: String,
    entries: Vec<Entry>,
    /// Per entry: the patterns that make it not report.
    allows: Vec<Vec<FancyRegex>>,
    skip_kinds: Vec<Kind>,
}

impl NoRedundantExpression {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let dict_options = options
            .and_then(|o| o.get("dictOptions"))
            .and_then(Value::as_object);
        let all = morpheme_dict::parse(include_str!("../data/redundant-expression.json"));
        let mut entries = Vec::new();
        let mut allows = Vec::new();
        for entry in all {
            let own = entry
                .id
                .as_deref()
                .and_then(|id| dict_options.and_then(|d| d.get(id)))
                .and_then(Value::as_object);
            let disabled = own
                .and_then(|o| o.get("disabled"))
                .and_then(Value::as_bool)
                .unwrap_or(entry.disabled);
            if disabled {
                continue;
            }
            let patterns = own
                .and_then(|o| o.get("allows"))
                .and_then(Value::as_array)
                .map_or_else(
                    || entry.allows.clone(),
                    |a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    },
                );
            allows.push(
                patterns
                    .iter()
                    .map(|p| jsre::pattern_regex(p))
                    .collect::<Result<Vec<_>, _>>()?,
            );
            entries.push(entry);
        }
        let skip_kinds = match opt_strings(options, "allowNodeTypes") {
            Some(types) => types
                .iter()
                .filter_map(|t| match t.as_str() {
                    "BlockQuote" => Some(Kind::BlockQuote),
                    "Link" => Some(Kind::Link),
                    "ReferenceDef" | "Definition" => Some(Kind::Definition),
                    "Code" => Some(Kind::InlineCode),
                    _ => None,
                })
                .collect(),
            None => vec![
                Kind::BlockQuote,
                Kind::Link,
                Kind::Definition,
                Kind::InlineCode,
            ],
        };
        Ok(Self {
            name,
            entries,
            allows,
            skip_kinds,
        })
    }

    /// `createExpected`.
    fn expected(entry: &Entry, tokens: &[Token], m: &Match) -> Option<String> {
        let expected = entry.expected.as_ref()?;
        let mut result = expected.clone();
        let mut actual_index = 0;
        for (index, token) in entry.tokens.iter().enumerate() {
            if m.skipped.get(index).copied().unwrap_or(false) {
                result = replace_all(&result, token.capture.as_deref(), "");
                continue;
            }
            if token.capture.is_some() {
                let actual = &tokens[*m.tokens.get(actual_index)?];
                let to = if token.capture_to_expected {
                    // The only such function: only "が" is dropped.
                    if actual.surface_form == "が" {
                        String::new()
                    } else {
                        return None;
                    }
                } else {
                    actual.surface_form.clone()
                };
                result = replace_all(&result, token.capture.as_deref(), &to);
            }
            actual_index += 1;
        }
        Some(result)
    }

    /// `createMessage`.
    fn message(entry: &Entry, tokens: &[Token], m: &Match) -> String {
        let id = entry.id.as_deref().unwrap_or_default();
        let mut result = entry.message.clone();
        let mut actual_index = 0;
        for (index, token) in entry.tokens.iter().enumerate() {
            if m.skipped.get(index).copied().unwrap_or(false) {
                result = replace_all(&result, token.capture.as_deref(), "");
                continue;
            }
            if token.capture.is_some()
                && let Some(&actual) = m.tokens.get(actual_index)
            {
                result = replace_all(
                    &result,
                    token.capture.as_deref(),
                    &tokens[actual].surface_form,
                );
            }
            actual_index += 1;
        }
        format!(
            "【{id}】 {result}\n解説: https://github.com/textlint-ja/textlint-rule-ja-no-redundant-expression#{id}"
        )
    }
}

impl Rule for NoRedundantExpression {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    #[allow(clippy::expect_used, reason = "invariant: a match has tokens")]
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        let mut ignored: Vec<(usize, usize)> = Vec::new();
        for (p, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Paragraph || doc.has_ancestor(p, &self.skip_kinds) {
                continue;
            }
            for d in doc.descendants(p) {
                let n = &doc.nodes[d];
                if self.skip_kinds.contains(&n.kind) {
                    ignored.push((n.start, n.end));
                }
            }
            let source = StringSource::new(doc.src, &paragraph_node(doc, p), &|_| Replace::None);
            let text = source.as_str();
            let tokens = morph.tokenize(text);
            for m in morpheme_dict::match_all(&self.entries, &tokens) {
                let entry = &self.entries[m.entry];
                let matched: String = m
                    .tokens
                    .iter()
                    .map(|&i| tokens[i].surface_form.as_str())
                    .collect();
                if !jsre::match_ranges(&matched, &self.allows[m.entry]).is_empty() {
                    continue;
                }
                let first = &tokens[m.tokens[0]];
                let last = &tokens[*m.tokens.last().expect("a match has tokens")];
                // Character positions to units of the generated text and back to
                // the source; a position that cannot be mapped is 0.
                let to_units = |word_position: usize| {
                    source
                        .original_index_from_index(word_position.saturating_sub(1), false)
                        .unwrap_or(0)
                };
                let first_index = to_units(first.word_position);
                let last_index = to_units(last.word_position);
                let para_start = node.start;
                let at = |units: usize| para_start + byte_at_u16(&doc.src[para_start..], units);
                // An ignored node hides the finding.
                let start = at(first_index);
                if ignored.iter().any(|&(s, e)| s <= start && start < e) {
                    continue;
                }
                let message = Self::message(entry, &tokens, &m);
                let expected = Self::expected(entry, &tokens, &m);
                let fix = expected.filter(|e| *e != matched).map(|e| Fix {
                    start,
                    end: at(last_index + u16_len(&last.surface_form)),
                    text: e,
                });
                out.push(Violation {
                    index: start,
                    message,
                    fix,
                });
            }
        }
    }
}
