// Ported from Wireglyph (not publicly available) src/layout/text.ts, break opportunities (MIT, Copyright (c) sotola122)
//
//! Text fitting at break opportunities, as Wireglyph 3.x does it.
//!
//! Text breaks between unbreakable segments only: at white space, after `_`,
//! `-` and `/`, before `#`, at camelCase steps (`Packet|ID`, `DIPSW|Config`)
//! and around wide (CJK) glyphs outside kinsoku pairs. Hex literals and
//! `bit[n-m]` ranges are atomic. A segment that cannot fit a line on its own
//! is split between glyphs as a last resort.
//!
//! The DIP switch tables use this fit. The packet, register map and memory map
//! renderers still use [`fit_then_wrap`](super::text::fit_then_wrap) of the
//! 2.x text module, which wraps at the smallest font size and breaks CJK text
//! at any glyph.

use std::sync::LazyLock;

use regex::Regex;

use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::js;
use crate::layout::text::{FittedText, glyph_em, is_wide_glyph, min_glyph_width, split_lines};
use puzzle_dsl_core::round_to_fixed;

/// Literals that never break: `0x1F`, `bit[7-0]`.
static ATOMIC: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"0x[0-9A-Fa-f]+|bit\[[0-9]+\s*-\s*[0-9]+\]"));

const BREAK_AFTER: &str = "_-/";
const NO_BREAK_BEFORE: &str = "!),.:;?]}、。，．・ー）」』】〕";
const NO_BREAK_AFTER: &str = "([{（「『【〔";

fn is_wide(c: char) -> bool {
    is_wide_glyph(u32::from(c))
}

/// Sum of advances in em, accumulated left to right from `start`.
fn add_em(start: f64, text: &str) -> f64 {
    text.chars().fold(start, |em, c| em + glyph_em(c))
}

/// Whether a line may break between `chars[index - 1]` and `chars[index]`.
fn breaks_before(chars: &[char], index: usize) -> bool {
    let (previous, current) = (chars[index - 1], chars[index]);
    if NO_BREAK_BEFORE.contains(current) || NO_BREAK_AFTER.contains(previous) {
        return false;
    }
    if BREAK_AFTER.contains(previous) || current == '#' {
        return true;
    }
    if is_wide(previous) || is_wide(current) {
        return true;
    }
    if previous.is_ascii_lowercase() && current.is_ascii_uppercase() {
        return true;
    }
    // `DIPSWConfig` -> `DIPSW|Config`: the last capital of a run starts a word
    // when at least two lowercase letters follow it.
    previous.is_ascii_uppercase()
        && current.is_ascii_uppercase()
        && chars.get(index + 1).is_some_and(char::is_ascii_lowercase)
        && chars.get(index + 2).is_some_and(char::is_ascii_lowercase)
}

/// An unbreakable run of text (or a run of white space) and its advance in em.
struct Segment {
    text: String,
    space: bool,
    em: f64,
}

fn push_word(text: String, out: &mut Vec<Segment>) {
    let em = add_em(0.0, &text);
    out.push(Segment {
        text,
        space: false,
        em,
    });
}

fn word_segments(word: &str, out: &mut Vec<Segment>) {
    let chars: Vec<char> = word.chars().collect();
    // Char indexes that may not start a new segment (inside an atomic literal).
    let mut inside = vec![false; chars.len()];
    if word.contains("0x") || word.contains("bit[") {
        // Matches never overlap, so each one is located from the end of the previous one.
        let (mut byte, mut char_index) = (0, 0);
        for m in ATOMIC.find_iter(word) {
            let start = char_index + word[byte..m.start()].chars().count();
            let length = m.as_str().chars().count();
            for flag in &mut inside[start + 1..start + length] {
                *flag = true;
            }
            (byte, char_index) = (m.end(), start + length);
        }
    }
    let mut start = 0;
    for index in 1..chars.len() {
        if inside[index] || !breaks_before(&chars, index) {
            continue;
        }
        push_word(chars[start..index].iter().collect(), out);
        start = index;
    }
    if !chars.is_empty() {
        push_word(chars[start..].iter().collect(), out);
    }
}

fn segment_text(text: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let space = js::is_space(first);
        let end = rest
            .char_indices()
            .find(|&(_, c)| js::is_space(c) != space)
            .map_or(rest.len(), |(index, _)| index);
        let run = &rest[..end];
        if space {
            segments.push(Segment {
                text: run.to_owned(),
                space: true,
                em: add_em(0.0, run),
            });
        } else {
            word_segments(run, &mut segments);
        }
        rest = &rest[end..];
    }
    segments
}

fn segment_paragraphs(text: &str) -> Vec<Vec<Segment>> {
    split_lines(text).into_iter().map(segment_text).collect()
}

/// Greedy wrap of one paragraph at break opportunities. A segment wider than
/// the line is split between glyphs when `split_words` is set, and fails the
/// whole wrap (`None`) otherwise.
fn wrap_segments(
    segments: &[Segment],
    width: f64,
    font_size: f64,
    split_words: bool,
) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_em = 0.0;
    let mut pending_space = String::new();
    let mut flush = |current: &mut String, current_em: &mut f64, pending: &mut String| {
        lines.push(std::mem::take(current));
        *current_em = 0.0;
        pending.clear();
    };
    for segment in segments {
        if segment.space {
            if !current.is_empty() {
                pending_space.push_str(&segment.text);
            }
            continue;
        }
        if !current.is_empty() {
            // Accumulate glyph by glyph, as `measure_text_width` does: widths
            // sized from that measure sit exactly on the limit.
            let joined = add_em(add_em(current_em, &pending_space), &segment.text);
            if joined * font_size <= width {
                current.push_str(&pending_space);
                current.push_str(&segment.text);
                current_em = joined;
                pending_space.clear();
                continue;
            }
            flush(&mut current, &mut current_em, &mut pending_space);
        }
        if segment.em * font_size <= width {
            current.clone_from(&segment.text);
            current_em = segment.em;
            continue;
        }
        if !split_words {
            return None;
        }
        for c in segment.text.chars() {
            let em = glyph_em(c);
            if !current.is_empty() && (current_em + em) * font_size > width {
                flush(&mut current, &mut current_em, &mut pending_space);
            }
            current.push(c);
            current_em += em;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    Some(lines)
}

fn check_text_width(width: f64, font_size: f64) -> Result<(), WireglyphError> {
    if width.is_finite()
        && font_size.is_finite()
        && font_size > 0.0
        && width >= min_glyph_width(font_size)
    {
        return Ok(());
    }
    Err(WireglyphError::coded(
        codes::PKT_E_TEXT_WIDTH,
        "packet text needs at least one glyph of usable width; increase the field/detail width or reduce columns per line.",
        None,
    ))
}

fn wrap_paragraphs(
    paragraphs: &[Vec<Segment>],
    width: f64,
    font_size: f64,
    split_words: bool,
) -> Result<Option<Vec<String>>, WireglyphError> {
    check_text_width(width, font_size)?;
    let mut lines = Vec::new();
    for paragraph in paragraphs {
        match wrap_segments(paragraph, width, font_size, split_words) {
            Some(wrapped) => lines.extend(wrapped),
            None => return Ok(None),
        }
    }
    Ok(Some(lines))
}

/// `fitThenWrap` of Wireglyph 3.x. Fits `text` into `width`, in order of
/// preference: one line at `font_size`; one line shrunk toward `min_font_size`;
/// lines broken at break opportunities, at the largest size (down to
/// `min_font_size`) where every word fits; and only then words split between
/// glyphs at `min_font_size`.
pub fn fit_text(
    text: &str,
    width: f64,
    font_size: f64,
    min_font_size: f64,
) -> Result<FittedText, WireglyphError> {
    let floor = font_size.min(min_font_size.max(min_glyph_width(1.0)));
    let em = add_em(0.0, text);
    if em * font_size <= width {
        return Ok(FittedText {
            lines: vec![text.to_owned()],
            font_size,
        });
    }
    if floor < font_size - 0.01 && em * floor <= width {
        let (mut low, mut high) = (floor, font_size);
        for _ in 0..14 {
            let mid = f64::midpoint(low, high);
            if em * mid <= width {
                low = mid;
            } else {
                high = mid;
            }
        }
        return Ok(FittedText {
            lines: vec![text.to_owned()],
            font_size: round_to_fixed(low, 4),
        });
    }
    let paragraphs = segment_paragraphs(text);
    let widest = paragraphs
        .iter()
        .flatten()
        .filter(|segment| !segment.space)
        .fold(0.0, |widest, segment| f64::max(widest, segment.em));
    if widest * floor <= width {
        let fitted = font_size.min(floor.max(((width / widest) * 1e4).floor() / 1e4));
        if let Some(lines) = wrap_paragraphs(&paragraphs, width, fitted, false)? {
            return Ok(FittedText {
                lines,
                font_size: fitted,
            });
        }
    }
    let lines = wrap_paragraphs(&paragraphs, width, floor, true)?.unwrap_or_default();
    Ok(FittedText {
        lines,
        font_size: floor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: f64, size: f64) -> Vec<String> {
        let paragraphs = segment_paragraphs(text);
        wrap_paragraphs(&paragraphs, width, size, true)
            .unwrap()
            .unwrap()
    }

    fn words(text: &str) -> Vec<String> {
        segment_text(text)
            .into_iter()
            .filter(|segment| !segment.space)
            .map(|segment| segment.text)
            .collect()
    }

    #[test]
    fn words_break_at_punctuation_case_steps_and_cjk() {
        assert_eq!(words("read_only"), ["read_", "only"]);
        assert_eq!(words("a-b/c"), ["a-", "b/", "c"]);
        assert_eq!(words("FrameCount"), ["Frame", "Count"]);
        assert_eq!(words("DIPSWConfig"), ["DIPSW", "Config"]);
        assert_eq!(words("ABC"), ["ABC"]);
        assert_eq!(words("a#b"), ["a", "#b"]);
        assert_eq!(words("起動(通常)"), ["起", "動", "(通", "常)"]);
        assert_eq!(words("起動。"), ["起", "動。"]);
    }

    #[test]
    fn hex_literals_and_bit_ranges_stay_whole() {
        assert_eq!(words("0xDEAD_BEEF"), ["0xDEAD_", "BEEF"]);
        assert_eq!(words("addr0x1F-end"), ["addr0x1F-", "end"]);
        assert_eq!(words("bit[7-0]x"), ["bit[7-0]x"]);
    }

    #[test]
    fn a_wrap_keeps_whole_words_and_drops_the_space_at_a_break() {
        // 10 em per line at 1 px: "ab" is 1.3 em.
        let wrapped = lines("ab ab ab ab ab ab ab ab ab", 4.0, 1.0);
        assert!(wrapped.len() > 1);
        for line in &wrapped {
            assert!(!line.starts_with(' ') && !line.ends_with(' '), "{line:?}");
        }
        assert_eq!(wrapped.join(" "), "ab ab ab ab ab ab ab ab ab");
    }

    #[test]
    fn fitting_prefers_one_line_then_a_smaller_line_then_wrapping() {
        let one = fit_text("Boot", 1000.0, 10.0, 6.0).unwrap();
        assert_eq!((one.lines.len(), one.font_size), (1, 10.0));
        // "Boot mode" is about 5.4 em: 54 px at 10, 32.4 px at 6.
        let shrunk = fit_text("Boot mode", 40.0, 10.0, 6.0).unwrap();
        assert_eq!(shrunk.lines, ["Boot mode"]);
        assert!(shrunk.font_size < 10.0 && shrunk.font_size >= 6.0);
        let wrapped = fit_text("Boot mode select", 40.0, 10.0, 6.0).unwrap();
        assert!(wrapped.lines.len() > 1);
        assert!(wrapped.font_size >= 6.0);
        assert!(wrapped.lines.iter().all(|l| !l.contains("Boot mode ")));
    }

    #[test]
    fn a_word_wider_than_the_line_is_split_at_the_floor_size() {
        let fitted = fit_text("Unbreakable", 20.0, 10.0, 6.0).unwrap();
        assert_eq!(fitted.font_size, 6.0);
        assert!(fitted.lines.len() > 1);
        assert_eq!(fitted.lines.concat(), "Unbreakable");
    }

    #[test]
    fn japanese_text_wraps_at_the_full_size_when_it_cannot_shrink_to_one_line() {
        let fitted = fit_text("あいうえおかきくけこ", 60.0, 10.0, 8.0).unwrap();
        assert!(fitted.lines.len() > 1);
        assert!(fitted.lines.iter().all(|l| l.chars().count() >= 2));
        assert_eq!(fitted.lines.concat(), "あいうえおかきくけこ");
    }

    #[test]
    fn a_box_without_room_for_one_glyph_is_an_error() {
        let e = fit_text("Boot mode", 1.0, 10.0, 6.0).unwrap_err();
        assert_eq!(e.code, Some(codes::PKT_E_TEXT_WIDTH));
    }
}
