//! The rules of `textlint-rule-preset-ja-technical-writing` that read
//! morphemes: `no-mix-dearu-desumasu`, `no-doubled-joshi`,
//! `no-doubled-conjunction`, `no-doubled-conjunctive-particle-ga`,
//! `no-dropping-the-ra`, `no-double-negative-ja` and `ja-no-successive-word`.

use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use serde_json::{Map, Value};

use super::tw_chars::{opt_bool, opt_str, opt_strings};
use super::{Ctx, Rule, Violation};
use crate::doc::{Doc, Kind};
use crate::jsre;
use crate::morph::Token;
use crate::sentence::{DEFAULT_SEPARATORS, SentChild, Sentence, split};
use crate::strsrc::{Replace, SType, StringSource, paragraph_node, sentence_node};
use crate::text::{byte_at_u16, u16_len};

// --- no-mix-dearu-desumasu ----------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prefer {
    Auto,
    Desumasu,
    Dearu,
}

impl Prefer {
    fn parse(options: Option<&Map<String, Value>>, key: &str) -> Result<Self, String> {
        match opt_str(options, key).unwrap_or("") {
            "" => Ok(Self::Auto),
            "ですます" => Ok(Self::Desumasu),
            "である" => Ok(Self::Dearu),
            other => Err(format!(
                "{key} should be \"\", \"ですます\" or \"である\", not \"{other}\""
            )),
        }
    }
}

const DESU: &str = "特殊・デス";
const MASU: &str = "特殊・マス";
const DEARU: &str = "特殊・ダ";

/// One "ですます" or "である" found by `analyze`.
struct Style {
    dearu: bool,
    value: String,
    /// Character index in the analyzed text.
    index: usize,
}

fn find_next_puncture(tokens: &[Token], from: usize) -> Option<usize> {
    (from + 1..tokens.len()).find(|&i| {
        let t = &tokens[i];
        t.surface_form.contains('、')
            || t.surface_form.contains('。')
            || t.conjugated_type.contains("特殊")
            || t.pos == "名詞"
    })
}

fn is_last_token(tokens: &[Token], index: usize) -> bool {
    match find_next_puncture(tokens, index) {
        None => true,
        Some(i) => tokens[i]
            .surface_form
            .chars()
            .any(|c| matches!(c, '!' | '?' | '！' | '？' | '。')),
    }
}

/// `analyze-desumasu-dearu`.
fn analyze(tokens: &[Token], ignore_conjunction: bool) -> Vec<Style> {
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let next = tokens.get(i + 1);
        let hit = if token.conjugated_type == DEARU {
            token.pos == "助動詞"
                && token.conjugated_form == "連用形"
                && next.is_some_and(|n| n.conjugated_type == "五段・ラ行アル")
                && (!ignore_conjunction || is_last_token(tokens, i))
        } else if token.conjugated_type == DESU || token.conjugated_type == MASU {
            token.basic_form != "やす"
                && token.conjugated_form == "基本形"
                && (!ignore_conjunction || is_last_token(tokens, i))
        } else {
            false
        };
        if !hit {
            continue;
        }
        let end = find_next_puncture(tokens, i).unwrap_or(tokens.len());
        let value: String = tokens[i..(end + 1).min(tokens.len())]
            .iter()
            .map(|t| t.surface_form.as_str())
            .collect();
        out.push(Style {
            dearu: token.conjugated_type == DEARU,
            value,
            index: token.word_position - 1,
        });
    }
    out
}

struct Hit {
    node_start: usize,
    /// (character index in the node's text, matched text)
    matches: Vec<(usize, String)>,
    text: String,
}

struct Checker {
    prefer: Prefer,
    label: &'static str,
    dearu_count: usize,
    desumasu_count: usize,
    dearu_hits: Vec<Hit>,
    desumasu_hits: Vec<Hit>,
}

impl Checker {
    fn new(prefer: Prefer, label: &'static str) -> Self {
        Self {
            prefer,
            label,
            dearu_count: 0,
            desumasu_count: 0,
            dearu_hits: Vec::new(),
            desumasu_hits: Vec::new(),
        }
    }

    fn check(&mut self, ctx: &Ctx, node_start: usize, text: &str, strict: bool) {
        let morph = ctx.morph();
        let tokens = morph.tokenize(text);
        let results = analyze(&tokens, !strict);
        let dearu: Vec<&Style> = results.iter().filter(|r| r.dearu).collect();
        let desumasu: Vec<&Style> = results.iter().filter(|r| !r.dearu).collect();
        let hit = |styles: &[&Style]| Hit {
            node_start,
            matches: styles.iter().map(|s| (s.index, s.value.clone())).collect(),
            text: text.to_string(),
        };
        if !dearu.is_empty() {
            self.dearu_count += dearu.len();
            self.dearu_hits.push(hit(&dearu));
        }
        if !desumasu.is_empty() {
            self.desumasu_count += desumasu.len();
            self.desumasu_hits.push(hit(&desumasu));
        }
    }

    fn is_over(&self) -> bool {
        match self.prefer {
            Prefer::Desumasu => self.dearu_count != 0,
            Prefer::Dearu => self.desumasu_count != 0,
            Prefer::Auto => self.dearu_count != 0 && self.desumasu_count != 0,
        }
    }

    /// The style that is preferred; the other one is reported.
    fn over_type_is_dearu(&self) -> bool {
        match self.prefer {
            Prefer::Dearu => true,
            Prefer::Desumasu => false,
            Prefer::Auto => self.dearu_count > self.desumasu_count,
        }
    }

    fn message(&self, value: &str) -> String {
        let top = if self.over_type_is_dearu() {
            if self.prefer == Prefer::Dearu {
                "\"である\"調 でなければなりません\n=> \"である\"調 であるべき箇所に、次の \"ですます\"調 の箇所があります"
            } else {
                "\"である\"調 と \"ですます\"調 が混在\n=> \"である\"調 の文体に、次の \"ですます\"調 の箇所があります"
            }
        } else if self.prefer == Prefer::Desumasu {
            "\"ですます\"調 でなければなりません\n=> \"ですます\"調 であるべき箇所に、次の \"である\"調 の箇所があります"
        } else {
            "\"である\"調 と \"ですます\"調 が混在\n=> \"ですます\"調 の文体に、次の \"である\"調 の箇所があります"
        };
        format!(
            "{}: {top}: \"{value}\"\nTotal:\nである  : {}\nですます: {}\n",
            self.label, self.dearu_count, self.desumasu_count
        )
    }

    fn checkout(&self, ignored: &[(usize, usize)], out: &mut Vec<Violation>) {
        if !self.is_over() {
            return;
        }
        let hits = if self.over_type_is_dearu() {
            &self.desumasu_hits
        } else {
            &self.dearu_hits
        };
        for hit in hits {
            for (index, value) in &hit.matches {
                let at = hit.node_start + byte_at_u16(&hit.text, *index);
                if ignored.iter().any(|&(s, e)| s <= at && at < e) {
                    continue;
                }
                out.push(Violation {
                    index: at,
                    message: self.message(value),
                    fix: None,
                });
            }
        }
    }
}

/// `no-mix-dearu-desumasu`: the polite and the plain style in one document.
pub(crate) struct NoMixDearuDesumasu {
    name: String,
    header: Prefer,
    body: Prefer,
    list: Prefer,
    strict: bool,
}

impl NoMixDearuDesumasu {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        Ok(Self {
            name,
            header: Prefer::parse(options, "preferInHeader")?,
            body: Prefer::parse(options, "preferInBody")?,
            list: Prefer::parse(options, "preferInList")?,
            strict: opt_bool(options, "strict").unwrap_or(false),
        })
    }
}

impl Rule for NoMixDearuDesumasu {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let mut body = Checker::new(self.body, "本文");
        let mut header = Checker::new(self.header, "見出し");
        let mut list = Checker::new(self.list, "箇条書き");
        let mut ignored: Vec<(usize, usize)> = Vec::new();
        let ignored_kinds = [
            Kind::Link,
            Kind::InlineCode,
            Kind::Image,
            Kind::BlockQuote,
            Kind::Emphasis,
        ];
        for (i, node) in doc.nodes.iter().enumerate() {
            match node.kind {
                Kind::Heading => header.check(ctx, node.start, doc.slice(node), self.strict),
                Kind::ListItem => list.check(ctx, node.start, doc.slice(node), self.strict),
                Kind::Paragraph => {
                    if doc.has_ancestor(i, &ignored_kinds)
                        || doc.has_ancestor(i, &[Kind::Heading, Kind::ListItem])
                    {
                        continue;
                    }
                    for d in doc.descendants(i) {
                        let n = &doc.nodes[d];
                        if ignored_kinds.contains(&n.kind) {
                            ignored.push((n.start, n.end));
                        }
                    }
                    body.check(ctx, node.start, doc.slice(node), self.strict);
                }
                _ => {}
            }
        }
        body.checkout(&ignored, out);
        header.checkout(&ignored, out);
        list.checkout(&ignored, out);
    }
}

// --- no-doubled-joshi ---------------------------------------------------

fn is_joshi(token: &Token) -> bool {
    token.pos.starts_with("助詞")
}

fn is_bracket_token(token: &Token) -> bool {
    token.pos == "記号" && (token.pos_detail_1 == "括弧開" || token.pos_detail_1 == "括弧閉")
}

/// `no-doubled-joshi`: the same particle twice within `min_interval` words.
pub(crate) struct NoDoubledJoshi {
    name: String,
    min_interval: usize,
    strict: bool,
    allow: Vec<String>,
    separators: Vec<char>,
    commas: Vec<String>,
}

impl NoDoubledJoshi {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let min_interval = match options.and_then(|o| o.get("min_interval")) {
            Some(v) => v.as_i64().unwrap_or(1),
            None => 1,
        };
        if min_interval <= 0 {
            return Err("options.min_intervalは1以上の数値を指定してください".into());
        }
        let chars = |key: &str, default: &[char]| -> Vec<char> {
            opt_strings(options, key).map_or_else(
                || default.to_vec(),
                |v| v.iter().filter_map(|s| s.chars().next()).collect(),
            )
        };
        Ok(Self {
            name,
            min_interval: min_interval as usize,
            strict: opt_bool(options, "strict").unwrap_or(false),
            allow: opt_strings(options, "allow").unwrap_or_default(),
            separators: chars("separatorCharacters", &DEFAULT_SEPARATORS),
            commas: opt_strings(options, "commaCharacters")
                .unwrap_or_else(|| vec!["、".into(), "，".into()]),
        })
    }
}

/// Consecutive particles are one token (`concatJoishiTokens`).
fn concat_joshi(tokens: &[Token]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for token in tokens {
        match out.last_mut() {
            Some(prev) if is_joshi(token) && is_joshi(prev) => {
                prev.surface_form.push_str(&token.surface_form);
                prev.pos.push_str(&token.pos);
                prev.pos_detail_1.push_str(&token.surface_form);
            }
            _ => out.push(token.clone()),
        }
    }
    out
}

fn match_exception(group: &[&Token], all: &[Token], all_index: &dyn Fn(&Token) -> usize) -> bool {
    let token = group[0];
    if token.pos_detail_1 == "連体化" {
        return true;
    }
    if token.pos_detail_1 == "格助詞" && token.surface_form == "を" {
        return true;
    }
    if token.pos_detail_1 == "接続助詞" && token.surface_form == "て" {
        return true;
    }
    if group.len() == 2
        && group[0].pos_detail_1 == "並立助詞"
        && group[1].pos_detail_1 == "並立助詞"
    {
        return true;
    }
    if group.len() == 2 && group[0].surface_form == "か" && group[1].surface_form == "か" {
        let last = all_index(group[1]);
        if last > 0 && all[last - 1].surface_form == "どう" {
            return true;
        }
    }
    false
}

/// UTF-16 offset of the byte offset `byte` in `src`.
fn u16_offset(src: &str, byte: usize) -> usize {
    u16_len(&src[..byte])
}

/// `toTextWithPrevWord`. The package looks the position of the previous word
/// (relative to the sentence text) up among the sentence's children (with
/// offsets in the whole file), so only sentences near the start of a file find
/// a node; the lookup is reproduced as it is.
fn text_with_prev_word(doc: &Doc, sentence: &Sentence, tokens: &[Token], index: usize) -> String {
    let token = &tokens[index];
    let default = format!("\"{}\"", token.surface_form);
    let Some(prev) = index.checked_sub(1).map(|i| &tokens[i]) else {
        return default;
    };
    let original = prev.word_position - 1;
    let found = sentence.children.iter().find(|c| {
        let (start, end) = match c {
            SentChild::Str { start, end }
            | SentChild::WhiteSpace { start, end }
            | SentChild::Punctuation { start, end } => (*start, *end),
            SentChild::Node(n) => (doc.nodes[*n].start, doc.nodes[*n].end),
        };
        u16_offset(doc.src, start) <= original && original < u16_offset(doc.src, end)
    });
    match found {
        None => default,
        Some(SentChild::Str { .. }) => format!("{}\"{}\"", prev.surface_form, token.surface_form),
        Some(SentChild::Node(n)) => format!("{}\"{}\"", doc.raw(*n), token.surface_form),
        Some(SentChild::WhiteSpace { start, end } | SentChild::Punctuation { start, end }) => {
            format!("{}\"{}\"", &doc.src[*start..*end], token.surface_form)
        }
    }
}

impl Rule for NoDoubledJoshi {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        for (p, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Paragraph
                || doc.has_ancestor(
                    p,
                    &[Kind::Link, Kind::Image, Kind::BlockQuote, Kind::Emphasis],
                )
            {
                continue;
            }
            for sentence in split(doc, p, &self.separators) {
                let snode = sentence_node(doc, &sentence);
                let source = StringSource::new(doc.src, &snode, &|n| {
                    if n.ty == SType::Code {
                        Replace::Mask('ー')
                    } else {
                        Replace::None
                    }
                });
                let text = source.as_str();
                let raw_tokens = morph.tokenize(text);
                let tokens = concat_joshi(&raw_tokens);
                let is_comma = |t: &Token| {
                    self.commas.contains(&t.surface_form) && (t.pos == "名詞" || t.pos == "記号")
                };
                // Indexes into `tokens` of the tokens that are counted.
                let countable: Vec<usize> = (0..tokens.len())
                    .filter(|&i| {
                        let t = &tokens[i];
                        if self.strict {
                            return is_joshi(t);
                        }
                        is_bracket_token(t)
                            || t.surface_form.chars().count() == 1
                                && t.surface_form
                                    .chars()
                                    .next()
                                    .is_some_and(|c| self.separators.contains(&c))
                            || is_comma(t)
                            || is_joshi(t)
                    })
                    .collect();
                // Group the particles by surface and kind, in order of appearance.
                let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
                for &i in countable.iter().filter(|&&i| is_joshi(&tokens[i])) {
                    let t = &tokens[i];
                    let key = format!(
                        "{}:{}.{}.{}.{}",
                        t.surface_form, t.pos, t.pos_detail_1, t.pos_detail_2, t.pos_detail_3
                    );
                    match groups.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, members)) => members.push(i),
                        None => groups.push((key, vec![i])),
                    }
                }
                for (key, members) in groups {
                    let name = key.split(':').next().unwrap_or_default().to_string();
                    if self.allow.contains(&name) {
                        continue;
                    }
                    if !self.strict {
                        let group: Vec<&Token> = members.iter().map(|&i| &tokens[i]).collect();
                        let position_of = |t: &Token| {
                            members
                                .iter()
                                .copied()
                                .find(|&i| std::ptr::eq(&raw const tokens[i], t))
                                .unwrap_or(0)
                        };
                        if match_exception(&group, &tokens, &position_of) {
                            continue;
                        }
                    }
                    if members.len() <= 1 {
                        continue;
                    }
                    for pair in members.windows(2) {
                        let (prev, current) = (pair[0], pair[1]);
                        let start = countable.iter().position(|&i| i == prev).unwrap_or(0);
                        let other = countable.iter().position(|&i| i == current).unwrap_or(0);
                        if other - start > self.min_interval {
                            continue;
                        }
                        let start_word = text_with_prev_word(doc, &sentence, &tokens, prev);
                        let end_word = text_with_prev_word(doc, &sentence, &tokens, current);
                        // `word_position` counts characters, and the package hands it
                        // to the map as if it counted UTF-16 units.
                        let word_index = tokens[current].word_position - 1;
                        let Some(units) = source.original_index_from_index(word_index, false)
                        else {
                            continue;
                        };
                        out.push(Violation {
                            index: sentence.start
                                + byte_at_u16(&doc.src[sentence.start..], units),
                            message: format!(
                                "一文に二回以上利用されている助詞 \"{name}\" がみつかりました。\n\n次の助詞が連続しているため、文を読みにくくしています。\n\n- {start_word}\n- {end_word}\n\n同じ助詞を連続して利用しない、文の中で順番を入れ替える、文を分割するなどを検討してください。\n"
                            ),
                            fix: None,
                        });
                    }
                }
            }
        }
    }
}

// --- no-doubled-conjunction ---------------------------------------------

/// `no-doubled-conjunction`: the same conjunction opening two sentences in a
/// row.
pub(crate) struct NoDoubledConjunction {
    name: String,
}

impl NoDoubledConjunction {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoDoubledConjunction {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        for (p, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Paragraph
                || doc.has_ancestor(
                    p,
                    &[Kind::Link, Kind::Image, Kind::BlockQuote, Kind::Emphasis],
                )
            {
                continue;
            }
            let sentences = split(doc, p, &DEFAULT_SEPARATORS);
            if sentences.is_empty() {
                continue;
            }
            // The conjunctions of each sentence.
            let found: Vec<Vec<Token>> = sentences
                .iter()
                .map(|s| {
                    let tokens = morph.tokenize(&doc.src[s.start..s.end]);
                    tokens
                        .iter()
                        .enumerate()
                        .filter(|(i, t)| {
                            // A space is not a break between conjunctions.
                            let after_space = *i > 0 && tokens[i - 1].pos_detail_1 == "空白";
                            t.pos == "接続詞" && !after_space
                        })
                        .map(|(_, t)| t.clone())
                        .collect()
                })
                .collect();
            let mut prev_token: Option<Token> = None;
            for i in 1..sentences.len() {
                let mut token = prev_token.clone();
                if let Some(first) = found[i - 1].first() {
                    token = Some(first.clone());
                }
                if let (Some(current), Some(token)) = (found[i].first(), token.as_ref())
                    && current.surface_form == token.surface_form
                {
                    let sentence = &sentences[i];
                    let raw = &doc.src[sentence.start..sentence.end];
                    out.push(Violation {
                        index: sentence.start + byte_at_u16(raw, current.word_position - 1),
                        message: format!(
                            "同じ接続詞（{}）が連続して使われています。",
                            current.surface_form
                        ),
                        fix: None,
                    });
                }
                prev_token = token;
            }
        }
    }
}

// --- no-doubled-conjunctive-particle-ga ---------------------------------

/// Line starts of `text` as `structured-source` finds them, in UTF-16 units.
fn structured_line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    let mut units = 0usize;
    let mut chars = text.chars().peekable();
    let total = u16_len(text);
    while let Some(c) = chars.next() {
        units += c.len_utf16();
        let terminator = match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                    units += 1;
                }
                true
            }
            '\n' | '\u{2028}' | '\u{2029}' => true,
            _ => false,
        };
        if terminator {
            // A terminator at the very end does not start a line.
            if units > total {
                break;
            }
            starts.push(units);
        }
    }
    starts
}

/// `no-doubled-conjunctive-particle-ga`: two "が" that join clauses in one
/// sentence.
pub(crate) struct NoDoubledConjunctiveParticleGa {
    name: String,
    separators: Vec<char>,
}

impl NoDoubledConjunctiveParticleGa {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self {
            name,
            separators: opt_strings(options, "separatorChars").map_or_else(
                || DEFAULT_SEPARATORS.to_vec(),
                |v| v.iter().filter_map(|s| s.chars().next()).collect(),
            ),
        }
    }
}

impl Rule for NoDoubledConjunctiveParticleGa {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        let file_lines = structured_line_starts(doc.src);
        for (p, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Paragraph
                || doc.has_ancestor(
                    p,
                    &[Kind::Link, Kind::Image, Kind::BlockQuote, Kind::Emphasis],
                )
            {
                continue;
            }
            let sentences = split(doc, p, &self.separators);
            let source = StringSource::new(doc.src, &paragraph_node(doc, p), &|_| Replace::None);
            let generated_lines = structured_line_starts(source.as_str());
            for sentence in sentences {
                let text = &doc.src[sentence.start..sentence.end];
                let tokens = morph.tokenize(text);
                // Brackets are not split into sentences: cut at the separators.
                let mut groups: Vec<Vec<&Token>> = Vec::new();
                let mut current: Vec<&Token> = Vec::new();
                for token in tokens.iter() {
                    let mut chars = token.surface_form.chars();
                    let is_separator = matches!((chars.next(), chars.next()),
                        (Some(c), None) if self.separators.contains(&c));
                    if is_separator {
                        groups.push(std::mem::take(&mut current));
                    } else {
                        current.push(token);
                    }
                }
                if !current.is_empty() {
                    groups.push(current);
                }
                for group in groups {
                    let ga: Vec<&&Token> = group
                        .iter()
                        .filter(|t| t.pos_detail_1 == "接続助詞" && t.surface_form == "が")
                        .collect();
                    if ga.len() <= 1 {
                        continue;
                    }
                    // The sentence's file position is looked up in the paragraph's
                    // generated text, whose lines are numbered from 1 again: it only
                    // resolves when the file has no more lines than the paragraph
                    // text has.
                    let line_index = file_lines
                        .partition_point(|&s| s <= u16_offset(doc.src, sentence.start))
                        - 1;
                    let column = u16_offset(doc.src, sentence.start) - file_lines[line_index];
                    let sentence_index = generated_lines
                        .get(line_index)
                        .and_then(|start| source.original_index_from_index(start + column, false))
                        .unwrap_or(0);
                    let units = sentence_index + (ga[0].word_position - 1);
                    out.push(Violation {
                        index: node.start + byte_at_u16(&doc.src[node.start..], units),
                        message: "文中に逆接の接続助詞 \"が\" が二回以上使われています。".into(),
                        fix: None,
                    });
                }
            }
        }
    }
}

// --- no-dropping-the-ra -------------------------------------------------

/// `no-dropping-the-ra`: "見れる", "食べれる" and the like.
pub(crate) struct NoDroppingTheRa {
    name: String,
}

impl NoDroppingTheRa {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoDroppingTheRa {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let morph = ctx.morph();
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text
                || doc.has_ancestor(
                    i,
                    &[Kind::Link, Kind::Image, Kind::BlockQuote, Kind::Emphasis],
                )
            {
                continue;
            }
            let text = doc.slice(node);
            let tokens = morph.tokenize(text);
            let message = "ら抜き言葉を使用しています。";
            for token in tokens.iter() {
                if token.pos == "動詞"
                    && (token.basic_form == "来れる" || token.basic_form == "見れる")
                {
                    // The package reports at `word_position`, one past the word.
                    out.push(Violation {
                        index: node.start + byte_at_u16(text, token.word_position),
                        message: message.into(),
                        fix: None,
                    });
                }
            }
            for pair in tokens.windows(2) {
                let (prev, current) = (&pair[0], &pair[1]);
                let target = prev.pos == "動詞"
                    && prev.pos_detail_1 == "自立"
                    && prev.conjugated_type == "一段"
                    && prev.conjugated_form == "未然形";
                let ra = current.pos == "動詞"
                    && current.pos_detail_1 == "接尾"
                    && current.basic_form == "れる";
                if target && ra {
                    out.push(Violation {
                        index: node.start + byte_at_u16(text, current.word_position - 1),
                        message: message.into(),
                        fix: None,
                    });
                }
            }
        }
    }
}

// --- no-double-negative-ja ----------------------------------------------

type Shape = &'static [(&'static str, &'static [&'static str])];
/// An expected morpheme: any of the shapes.
type Element = &'static [Shape];

/// One pattern: a message and the morphemes in a row.
struct Pattern {
    message: &'static str,
    elements: &'static [Element],
}

macro_rules! shape {
    ($(($k:expr, [$($v:expr),*])),* $(,)?) => { &[$(($k, &[$($v),*])),*] };
}

/// The patterns of each of the seven sub-rules, in the order they run. A
/// sub-rule has one or two patterns; the second is tried only when the first
/// did not match.
static DOUBLE_NEGATIVES: &[&[Pattern]] = &[
    // なくもない / なくはない
    &[
        Pattern {
            message: "二重否定: 〜なくもない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
        Pattern {
            message: "二重否定: 〜なくはない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
    ],
    // ないでもない / ないではない (the messages are the package's)
    &[
        Pattern {
            message: "二重否定: 〜ないでもない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![
                    ("surface_form", ["で"]),
                    ("conjugated_form", ["連用形"])
                ]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないではない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["で"]), ("pos", ["助詞"])]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
    ],
    // ないものでもない / ないものではない
    &[
        Pattern {
            message: "二重否定: 〜ないものでもない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["モノ"]), ("pos", ["名詞"])]],
                &[shape![
                    ("conjugated_form", ["連用形"]),
                    ("basic_form", ["だ"])
                ]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないものではない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["モノ"]), ("pos", ["名詞"])]],
                &[shape![
                    ("conjugated_form", ["連用形"]),
                    ("basic_form", ["だ"])
                ]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
    ],
    // ないことはない / ないこともない
    &[
        Pattern {
            message: "二重否定: 〜ないことはない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["コト"]), ("pos", ["名詞"])]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないこともない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["コト"]), ("pos", ["名詞"])]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[
                    shape![
                        ("basic_form", ["ない", "無い"]),
                        ("conjugated_type", ["特殊・ナイ"])
                    ],
                    shape![("basic_form", ["ない", "無い"]), ("pos", ["形容詞"])],
                ],
            ],
        },
    ],
    // ないわけでもない / ないわけではない
    &[
        Pattern {
            message: "二重否定: 〜ないわけでもない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["ワケ"]), ("pos", ["名詞"])]],
                &[shape![
                    ("conjugated_form", ["連用形"]),
                    ("basic_form", ["だ"])
                ]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[shape![
                    ("basic_form", ["ない", "無い"]),
                    ("pos", ["形容詞"])
                ]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないわけではない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("reading", ["ワケ"]), ("pos", ["名詞"])]],
                &[shape![
                    ("conjugated_form", ["連用形"]),
                    ("basic_form", ["だ"])
                ]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
    ],
    // ないといいきれない / ないとはいいきれない
    &[
        Pattern {
            message: "二重否定: 〜ないといいきれない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["と"]), ("pos", ["助詞"])]],
                &[shape![("reading", ["イイ"])]],
                &[shape![("reading", ["キレ"]), ("pos", ["動詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないとはいいきれない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["と"]), ("pos", ["助詞"])]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![("reading", ["イイ"])]],
                &[shape![("reading", ["キレ"]), ("pos", ["動詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
    ],
    // ないとはかぎらない / ないともかぎらない
    &[
        Pattern {
            message: "二重否定: 〜ないとはかぎらない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["と"]), ("pos", ["助詞"])]],
                &[shape![("surface_form", ["は"]), ("pos", ["助詞"])]],
                &[shape![("reading", ["カギラ"]), ("pos", ["動詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
        Pattern {
            message: "二重否定: 〜ないともかぎらない",
            elements: &[
                &[shape![("basic_form", ["ない", "無い"])]],
                &[shape![("surface_form", ["と"]), ("pos", ["助詞"])]],
                &[shape![("surface_form", ["も"]), ("pos", ["助詞"])]],
                &[shape![("reading", ["カギラ"]), ("pos", ["動詞"])]],
                &[shape![("basic_form", ["ない", "無い"])]],
            ],
        },
    ],
];

fn matches_element(token: &Token, element: Element) -> bool {
    element.iter().any(|shape| {
        shape.iter().all(|(key, values)| {
            token
                .field(key)
                .is_some_and(|actual| values.contains(&actual))
        })
    })
}

/// `expectTokenStream`: advances on a match; on a miss starts over without
/// looking at the same morpheme again.
fn stream_step(position: &mut usize, pattern: &Pattern, token: &Token) -> bool {
    if matches_element(token, pattern.elements[*position]) {
        *position += 1;
    } else {
        *position = 0;
    }
    if *position == pattern.elements.len() {
        *position = 0;
        return true;
    }
    false
}

/// `no-double-negative-ja`: "なくもない", "ないわけではない" and the like.
pub(crate) struct NoDoubleNegativeJa {
    name: String,
}

impl NoDoubleNegativeJa {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

impl Rule for NoDoubleNegativeJa {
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
            // The position of each pattern in its stream, per run of the text.
            let mut positions: Vec<Vec<usize>> = DOUBLE_NEGATIVES
                .iter()
                .map(|patterns| vec![0; patterns.len()])
                .collect();
            for token in tokens.iter() {
                for (rule, patterns) in DOUBLE_NEGATIVES.iter().enumerate() {
                    for (i, pattern) in patterns.iter().enumerate() {
                        // The first pattern that matches ends the sub-rule for
                        // this morpheme; later ones are not fed it.
                        if stream_step(&mut positions[rule][i], pattern, token) {
                            out.push(Violation {
                                index: node.start + byte_at_u16(text, token.word_position - 1),
                                message: pattern.message.into(),
                                fix: None,
                            });
                            break;
                        }
                    }
                }
            }
        }
    }
}

// --- ja-no-successive-word ----------------------------------------------

/// `ja-no-successive-word`: the same word twice in a row.
pub(crate) struct NoSuccessiveWord {
    name: String,
    allow_onomatopee: bool,
    allow_symbol: bool,
    allow_space: bool,
    allow: Vec<FancyRegex>,
    onomatopee: Regex,
}

impl NoSuccessiveWord {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let patterns = opt_strings(options, "allow").unwrap_or_default();
        Ok(Self {
            name,
            allow_onomatopee: opt_bool(options, "allowOnomatopee").unwrap_or(true),
            allow_symbol: opt_bool(options, "allowSymbol").unwrap_or(false),
            allow_space: opt_bool(options, "allowSpace").unwrap_or(false),
            allow: patterns
                .iter()
                .map(|p| jsre::pattern_regex(p))
                .collect::<Result<_, _>>()?,
            onomatopee: crate::static_regex("^[ァ-ロワヲンー]*$"),
        })
    }
}

impl Rule for NoSuccessiveWord {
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
            for pair in tokens.windows(2) {
                let (prev, next) = (&pair[0], &pair[1]);
                let word = &next.surface_form;
                if !self.allow.is_empty() && !jsre::match_ranges(word, &self.allow).is_empty() {
                    continue;
                }
                if prev.surface_form != *word {
                    continue;
                }
                let symbol = |t: &Token| t.pos == "記号" && t.pos_detail_1 == "一般";
                let space = |t: &Token| t.pos == "記号" && t.pos_detail_1 == "空白";
                let number = |t: &Token| t.pos == "名詞" && t.pos_detail_1 == "数";
                if self.allow_symbol && symbol(prev) && symbol(next) {
                    continue;
                }
                if self.allow_space && space(prev) && space(next) {
                    continue;
                }
                if number(prev) && number(next) {
                    continue;
                }
                if self.allow_onomatopee
                    && self.onomatopee.is_match(&prev.surface_form)
                    && self.onomatopee.is_match(word)
                {
                    continue;
                }
                out.push(Violation {
                    index: node.start + byte_at_u16(text, next.word_position.saturating_sub(1)),
                    message: format!("\"{word}\" が連続して2回使われています。"),
                    fix: None,
                });
            }
        }
    }
}
