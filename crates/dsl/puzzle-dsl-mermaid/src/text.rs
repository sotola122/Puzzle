// Ported from sotola122/beautiful-mermaid src/text-metrics.ts, src/multiline-utils.ts and
// src/styles.ts (MIT, Copyright (c) 2026 Craft Docs; fork maintained by sotola122).

//! Text width estimation by character class, label normalisation and
//! multi-line `<text>` rendering shared by every diagram type.

use std::fmt::Write as _;
use std::sync::OnceLock;

use puzzle_dsl_core::{RunTable, TextMeasurer, escape_xml_apos, js_number};
use regex::{Captures, Regex};

/// `LINE_HEIGHT_RATIO`.
pub const LINE_HEIGHT_RATIO: f64 = 1.3;

/// `FONT_SIZES` of `styles.ts`.
pub const FONT_SIZE_NODE_LABEL: f64 = 13.0;
pub const FONT_SIZE_EDGE_LABEL: f64 = 11.0;
pub const FONT_SIZE_GROUP_HEADER: f64 = 12.0;
/// `FONT_WEIGHTS` of `styles.ts`.
pub const FONT_WEIGHT_NODE_LABEL: f64 = 500.0;
pub const FONT_WEIGHT_EDGE_LABEL: f64 = 400.0;
pub const FONT_WEIGHT_GROUP_HEADER: f64 = 600.0;

/// `estimateMonoTextWidth`: `text.length` counts UTF-16 code units.
pub fn estimate_mono_text_width(text: &str, font_size: f64) -> f64 {
    text.encode_utf16().count() as f64 * font_size * 0.6
}

fn is_combining_mark(code: u32) -> bool {
    (0x0300..=0x036f).contains(&code)
        || (0x1ab0..=0x1aff).contains(&code)
        || (0x1dc0..=0x1dff).contains(&code)
        || (0x20d0..=0x20ff).contains(&code)
        || (0xfe20..=0xfe2f).contains(&code)
}

fn is_fullwidth(code: u32) -> bool {
    (0x1100..=0x115f).contains(&code)
        || (0x2e80..=0x2eff).contains(&code)
        || (0x2f00..=0x2fdf).contains(&code)
        || (0x3000..=0x303f).contains(&code)
        || (0x3040..=0x309f).contains(&code)
        || (0x30a0..=0x30ff).contains(&code)
        || (0x3100..=0x312f).contains(&code)
        || (0x3130..=0x318f).contains(&code)
        || (0x3190..=0x31ff).contains(&code)
        || (0x3200..=0x33ff).contains(&code)
        || (0x3400..=0x4dbf).contains(&code)
        || (0x4e00..=0x9fff).contains(&code)
        || (0xac00..=0xd7af).contains(&code)
        || (0xf900..=0xfaff).contains(&code)
        || (0xff00..=0xff60).contains(&code)
        || (0xffe0..=0xffe6).contains(&code)
        || code >= 0x20000
}

fn is_emoji(c: char) -> bool {
    let code = u32::from(c);
    // Every ASCII character, `#`, `*` and the digits included, is outside both properties.
    code >= 0x80
        && crate::emoji::EMOJI_RANGES
            .binary_search_by(|&(first, last)| {
                if last < code {
                    std::cmp::Ordering::Less
                } else if first > code {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
}

/// `getCharWidth`: the relative width of one character.
pub fn char_width(c: char) -> f64 {
    let code = u32::from(c);
    if is_combining_mark(code) {
        return 0.0;
    }
    if is_fullwidth(code) || is_emoji(c) {
        return 2.0;
    }
    match c {
        ' ' => 0.3,
        'W' | 'M' => 1.5,
        'w' | 'm' | '@' | '%' => 1.2,
        'i' | 'l' | 't' | 'f' | 'j' | 'I' | '1' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.4,
        '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '-' | '"' | '`' => 0.5,
        'r' => 0.8,
        'A'..='Z' => 1.2,
        _ => 1.0,
    }
}

/// beautiful-mermaid's width estimator as a [`TextMeasurer`].
#[derive(Debug)]
pub struct Measurer;

impl TextMeasurer for Measurer {
    fn advance(&self, c: char) -> f64 {
        char_width(c)
    }

    fn width(&self, text: &str, font_size: f64, weight: u16) -> f64 {
        measure_text_width(text, font_size, f64::from(weight))
    }
}

/// The table of `getCharWidth` over all code points, as the golden records it.
pub fn char_width_table() -> RunTable {
    RunTable::from_fn(char_width)
}

/// `measureTextWidth`.
pub fn measure_text_width(text: &str, font_size: f64, font_weight: f64) -> f64 {
    let base_ratio = if font_weight >= 600.0 {
        0.60
    } else if font_weight >= 500.0 {
        0.57
    } else {
        0.54
    };
    let mut total = 0.0;
    for c in text.chars() {
        total += char_width(c);
    }
    let min_padding = font_size * 0.15;
    total * font_size * base_ratio + min_padding
}

/// `MultilineMetrics`.
#[derive(Debug, Clone, PartialEq)]
pub struct Multiline {
    pub width: f64,
    pub height: f64,
    pub lines: Vec<String>,
    pub line_height: f64,
}

fn strip_tags_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| puzzle_dsl_core::static_regex(r"(?i)</?(?:b|strong|i|em|u|s|del)\s*>"))
}

/// `stripFormattingTags`.
pub fn strip_formatting_tags(text: &str) -> String {
    strip_tags_regex().replace_all(text, "").into_owned()
}

/// `measureMultilineText`.
pub fn measure_multiline(text: &str, font_size: f64, font_weight: f64) -> Multiline {
    let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let line_height = font_size * LINE_HEIGHT_RATIO;
    let mut max_width = 0.0;
    for line in &lines {
        let plain = strip_formatting_tags(line);
        let w = measure_text_width(&plain, font_size, font_weight);
        if w > max_width {
            max_width = w;
        }
    }
    Multiline {
        width: max_width,
        height: lines.len() as f64 * line_height,
        lines,
        line_height,
    }
}

// --- label normalisation ----------------------------------------------------

fn br_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| puzzle_dsl_core::static_regex(r"(?i)<br\s*/?>"))
}

fn sub_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| puzzle_dsl_core::static_regex(r"(?i)</?(?:sub|sup|small|mark)\s*>"))
}

fn bold_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| puzzle_dsl_core::static_regex(r"\*\*(.+?)\*\*"))
}

fn strike_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| puzzle_dsl_core::static_regex(r"~~(.+?)~~"))
}

/// `.replace(/(?<!\*)\*([^\s*](?:[^*]*[^\s*])?)\*(?!\*)/g, '<i>$1</i>')` without look-around.
///
/// The group cannot contain `*`, so for an opening `*` that is not preceded by `*` the group
/// is everything up to the next `*`; it must start and end with a non-space character and the
/// closing `*` must not be followed by another one.
fn italics(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*' && (i == 0 || chars[i - 1] != '*') {
            let start = i + 1;
            if let Some(rel) = chars[start..].iter().position(|&c| c == '*') {
                let end = start + rel;
                let body = &chars[start..end];
                let closes = end + 1 >= chars.len() || chars[end + 1] != '*';
                let inner_ok = !body.is_empty()
                    && !body[0].is_whitespace()
                    && !body[body.len() - 1].is_whitespace();
                if closes && inner_ok {
                    out.push_str("<i>");
                    out.extend(body);
                    out.push_str("</i>");
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `normalizeBrTags`.
pub fn normalize_br_tags(label: &str) -> String {
    let unquoted = if label.starts_with('"') && label.ends_with('"') {
        // `slice(1, -1)`: a lone quote leaves nothing.
        let inner = &label[1..];
        inner.strip_suffix('"').unwrap_or("")
    } else {
        label
    };
    let s = br_regex().replace_all(unquoted, "\n");
    let s = s.replace("\\n", "\n");
    let s = sub_regex().replace_all(&s, "");
    let s = bold_regex().replace_all(&s, "<b>$1</b>");
    let s = italics(&s);
    strike_regex().replace_all(&s, "<s>$1</s>").into_owned()
}

// --- inline formatting -> tspan ----------------------------------------------

fn format_tag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        puzzle_dsl_core::static_regex(r"(?i)<(/)?(?:(b|strong)|(i|em)|(u)|(s|del))\s*>")
    })
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags are independent switches parsed one-to-one from the source; a state enum would not model them"
)]
struct Segment<'a> {
    text: &'a str,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
}

#[allow(clippy::expect_used, reason = "invariant: match")]
fn parse_inline_formatting(line: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let (mut bold, mut italic, mut underline, mut strike) = (false, false, false, false);
    let mut last = 0;
    for caps in format_tag_regex().captures_iter(line) {
        let whole = caps.get(0).expect("match");
        if whole.start() > last {
            segments.push(Segment {
                text: &line[last..whole.start()],
                bold,
                italic,
                underline,
                strike,
            });
        }
        last = whole.end();
        let closing = caps.get(1).is_some();
        if caps.get(2).is_some() {
            bold = !closing;
        } else if caps.get(3).is_some() {
            italic = !closing;
        } else if caps.get(4).is_some() {
            underline = !closing;
        } else if caps.get(5).is_some() {
            strike = !closing;
        }
    }
    if last < line.len() {
        segments.push(Segment {
            text: &line[last..],
            bold,
            italic,
            underline,
            strike,
        });
    }
    segments
}

fn render_line_content(line: &str) -> String {
    if !format_tag_regex().is_match(line) {
        return escape_xml_apos(line);
    }
    let segments = parse_inline_formatting(line);
    if segments.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for seg in &segments {
        let escaped = escape_xml_apos(seg.text);
        if !seg.bold && !seg.italic && !seg.underline && !seg.strike {
            out.push_str(&escaped);
            continue;
        }
        let mut attrs: Vec<String> = Vec::new();
        if seg.bold {
            attrs.push("font-weight=\"bold\"".to_owned());
        }
        if seg.italic {
            attrs.push("font-style=\"italic\"".to_owned());
        }
        let mut deco: Vec<&str> = Vec::new();
        if seg.underline {
            deco.push("underline");
        }
        if seg.strike {
            deco.push("line-through");
        }
        if !deco.is_empty() {
            attrs.push(format!("text-decoration=\"{}\"", deco.join(" ")));
        }
        let _ = write!(out, "<tspan {}>{escaped}</tspan>", attrs.join(" "));
    }
    out
}

/// `renderMultilineText` with the default baseline shift of 0.35.
pub fn render_multiline_text(text: &str, cx: f64, cy: f64, font_size: f64, attrs: &str) -> String {
    render_multiline_text_shifted(text, cx, cy, font_size, attrs, 0.35)
}

/// `renderMultilineText`.
pub fn render_multiline_text_shifted(
    text: &str,
    cx: f64,
    cy: f64,
    font_size: f64,
    attrs: &str,
    baseline_shift: f64,
) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() == 1 {
        let dy = font_size * baseline_shift;
        return format!(
            "<text x=\"{}\" y=\"{}\" {attrs} dy=\"{}\">{}</text>",
            js_number(cx),
            js_number(cy),
            js_number(dy),
            render_line_content(text)
        );
    }
    let line_height = font_size * LINE_HEIGHT_RATIO;
    let first_dy = -((lines.len() as f64 - 1.0) / 2.0) * line_height + font_size * baseline_shift;
    let mut tspans = String::new();
    for (i, line) in lines.iter().enumerate() {
        let dy = if i == 0 { first_dy } else { line_height };
        let _ = write!(
            tspans,
            "<tspan x=\"{}\" dy=\"{}\">{}</tspan>",
            js_number(cx),
            js_number(dy),
            render_line_content(line)
        );
    }
    format!(
        "<text x=\"{}\" y=\"{}\" {attrs}>{tspans}</text>",
        js_number(cx),
        js_number(cy)
    )
}

/// `renderMultilineTextWithBackground`.
#[allow(clippy::too_many_arguments)]
pub fn render_multiline_text_with_background(
    text: &str,
    cx: f64,
    cy: f64,
    text_width: f64,
    text_height: f64,
    font_size: f64,
    padding: f64,
    text_attrs: &str,
    bg_attrs: &str,
) -> String {
    let bg_width = text_width + padding * 2.0;
    let bg_height = text_height + padding * 2.0;
    let rect = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {bg_attrs} />",
        js_number(cx - bg_width / 2.0),
        js_number(cy - bg_height / 2.0),
        js_number(bg_width),
        js_number(bg_height)
    );
    let text_el = render_multiline_text(text, cx, cy, font_size, text_attrs);
    format!("{rect}\n{text_el}")
}

/// Replaces regex matches by a function of the captures; kept here so that parsers
/// need no direct `regex` boilerplate for the common "first capture or default" case.
pub fn capture<'a>(caps: &'a Captures<'_>, index: usize) -> &'a str {
    caps.get(index).map_or("", |m| m.as_str())
}
