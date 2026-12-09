// Ported from Wireglyph (not publicly available) src/layout/text.ts (MIT, Copyright (c) sotola122)
//
//! Text width estimation and wrapping.
//!
//! Wireglyph never loads a font: a label's width is the sum of per-glyph
//! advances in em from a table, times the font size. The table was measured
//! in Chromium at weight 700 against Noto Sans CJK JP and padded by about 6 %,
//! so the estimate is an upper bound for the rendered text. Fit-then-wrap and
//! every containment check derive their geometry from it.

use std::sync::LazyLock;

use regex::Regex;

use crate::diagnostics::WireglyphError;
use crate::js::{self, SPACE_CLASS};
use puzzle_dsl_core::{RunTable, TextMeasurer, round_to_fixed};

/// Advance widths in em for code points `0x20..=0x7e`. A flat 0.6 em per ASCII
/// character under-reports upper case (up to 0.92 em for `M` and `W`) and
/// made labels spill into the neighbouring cell.
const ASCII_EM_TABLE: [f64; 95] = [
    0.300, 0.392, 0.612, 0.625, 0.625, 1.021, 0.784, 0.346, 0.401, 0.401, //
    0.537, 0.625, 0.345, 0.392, 0.345, 0.410, 0.625, 0.625, 0.625, 0.625, //
    0.625, 0.625, 0.625, 0.625, 0.625, 0.625, 0.345, 0.345, 0.625, 0.625, //
    0.625, 0.545, 1.067, 0.680, 0.722, 0.695, 0.757, 0.652, 0.620, 0.760, //
    0.802, 0.350, 0.602, 0.727, 0.613, 0.904, 0.794, 0.816, 0.707, 0.816, //
    0.723, 0.662, 0.663, 0.793, 0.656, 0.970, 0.665, 0.615, 0.650, 0.401, //
    0.410, 0.401, 0.625, 0.601, 0.664, 0.627, 0.683, 0.559, 0.683, 0.616, //
    0.394, 0.633, 0.678, 0.322, 0.324, 0.640, 0.334, 1.022, 0.680, 0.664, //
    0.683, 0.683, 0.462, 0.525, 0.446, 0.675, 0.611, 0.915, 0.596, 0.609, //
    0.542, 0.401, 0.314, 0.401, 0.625,
];

const WIDE_EM: f64 = 1.0;
/// Non-ASCII glyphs without a measured advance (accented Latin, Greek, ...).
const FALLBACK_EM: f64 = 0.72;
/// The narrowest advance the estimator assigns, used as the glyph floor.
const MIN_GLYPH_EM: f64 = 0.6;

/// The advance of one code point in em (`glyphEm`).
pub fn glyph_em(c: char) -> f64 {
    let code = u32::from(c);
    if (0x20..=0x7e).contains(&code) {
        return ASCII_EM_TABLE[(code - 0x20) as usize];
    }
    if is_wide_glyph(code) {
        WIDE_EM
    } else {
        FALLBACK_EM
    }
}

/// East-Asian-Width-style wide glyphs: CJK, Hangul, kana, fullwidth forms, emoji.
pub(crate) fn is_wide_glyph(code: u32) -> bool {
    matches!(
        code,
        0x1100..=0x115f
            | 0x2329..=0x232a
            | 0x2e80..=0xa4cf
            | 0xac00..=0xd7a3
            | 0xf900..=0xfaff
            | 0xfe10..=0xfe19
            | 0xfe30..=0xfe6f
            | 0xff00..=0xff60
            | 0xffe0..=0xffe6
            | 0x1f300..=0x1faff
    )
}

/// `measureTextWidth`: the estimated width of `text` at `font_size`.
pub fn measure_text_width(text: &str, font_size: f64) -> f64 {
    let em = text.chars().fold(0.0, |sum, c| sum + glyph_em(c));
    em * font_size
}

/// The Wireglyph width estimator as a [`TextMeasurer`] (`weight` is ignored).
#[derive(Debug, Clone, Copy, Default)]
pub struct WireglyphMeasurer;

impl TextMeasurer for WireglyphMeasurer {
    fn advance(&self, c: char) -> f64 {
        glyph_em(c)
    }

    fn width(&self, text: &str, font_size: f64, _weight: u16) -> f64 {
        measure_text_width(text, font_size)
    }
}

/// The em table over every code point as a run-length table, the form of the
/// `glyph-em-runs.json` golden.
pub fn glyph_em_table() -> &'static RunTable {
    static TABLE: LazyLock<RunTable> = LazyLock::new(|| RunTable::from_fn(glyph_em));
    &TABLE
}

pub(crate) fn min_glyph_width(font_size: f64) -> f64 {
    MIN_GLYPH_EM * font_size
}

/// ``bit[12-0]``, ``b7``, ``0x1F``, words, white space, anything else.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    let s = SPACE_CLASS;
    puzzle_dsl_core::static_regex(&format!(
        r"bit\[[0-9]+[{s}]*-[{s}]*[0-9]+\]|b[0-9]+|0x[0-9A-Fa-f]+|[A-Za-z0-9_]+|[{s}]+|(?s:.)"
    ))
});

fn is_white_space(token: &str) -> bool {
    !token.is_empty() && token.chars().all(js::is_space)
}

/// Breaks `token` at the character where the line would exceed `width`.
fn wrap_token_chars(token: &str, width: f64, font_size: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for c in token.chars() {
        let mut next = current.clone();
        next.push(c);
        if !current.is_empty() && measure_text_width(&next, font_size) > width {
            lines.push(std::mem::take(&mut current));
            current.push(c);
        } else {
            current = next;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn wrap_paragraph(text: &str, width: f64, font_size: f64) -> Vec<String> {
    let tokens: Vec<&str> = TOKEN.find_iter(text).map(|m| m.as_str()).collect();
    if tokens.is_empty() {
        return vec![String::new()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for token in tokens {
        if is_white_space(token) {
            if current.is_empty() {
                continue;
            }
            let with_space = format!("{current}{token}");
            if measure_text_width(&with_space, font_size) <= width {
                current = with_space;
            } else {
                lines.push(std::mem::take(&mut current));
            }
            continue;
        }
        if measure_text_width(token, font_size) > width {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut pieces = wrap_token_chars(token, width, font_size);
            let last = pieces.pop().unwrap_or_default();
            lines.extend(pieces);
            current = last;
            continue;
        }
        let candidate = format!("{current}{token}");
        if current.is_empty() || measure_text_width(&candidate, font_size) <= width {
            current = candidate;
            continue;
        }
        lines.push(std::mem::take(&mut current));
        token.clone_into(&mut current);
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// Splits on `\r\n`, `\r` and `\n`.
pub(crate) fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    lines.push(&text[start..]);
    lines
}

/// `wrapPacketText`: `text` broken into lines no wider than `width`, at word
/// and token boundaries where it can (`bit[3-0]` and `0x1F` stay whole),
/// inside a token where it cannot. Fails if not even one glyph fits.
pub fn wrap_packet_text(
    text: &str,
    width: f64,
    font_size: f64,
) -> Result<Vec<String>, WireglyphError> {
    if !width.is_finite()
        || !font_size.is_finite()
        || font_size <= 0.0
        || width < min_glyph_width(font_size)
    {
        return Err(WireglyphError::plain(
            "PKT_E_TEXT_WIDTH: packet text needs at least one glyph of usable width; increase the field/detail width or reduce columns per line.",
        ));
    }
    Ok(split_lines(text)
        .into_iter()
        .flat_map(|paragraph| wrap_paragraph(paragraph, width, font_size))
        .collect())
}

/// The result of [`fit_then_wrap`].
#[derive(Debug, Clone, PartialEq)]
pub struct FittedText {
    pub lines: Vec<String>,
    pub font_size: f64,
}

/// `fitThenWrap`: one line at `font_size` if it fits, else one line at the
/// largest smaller size that fits (down to `min_font_size`), else wrapped at
/// the smallest size.
pub fn fit_then_wrap(
    text: &str,
    width: f64,
    font_size: f64,
    min_font_size: f64,
) -> Result<FittedText, WireglyphError> {
    let floor = font_size.min(min_font_size.max(min_glyph_width(1.0)));
    if measure_text_width(text, font_size) <= width {
        return Ok(FittedText {
            lines: vec![text.to_owned()],
            font_size,
        });
    }
    if floor < font_size - 0.01 && measure_text_width(text, floor) <= width {
        let (mut low, mut high) = (floor, font_size);
        for _ in 0..14 {
            let mid = f64::midpoint(low, high);
            if measure_text_width(text, mid) <= width {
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
    Ok(FittedText {
        lines: wrap_packet_text(text, width, floor)?,
        font_size: floor,
    })
}

/// `textBoxWidth`: the text width inside a box after `padding`, the whole box
/// when it is too narrow for the padding.
pub fn text_box_width(box_width: f64, font_size: f64, padding: f64) -> f64 {
    if box_width >= font_size + padding {
        box_width - padding
    } else {
        box_width
    }
}

/// `packetTextBlockHeight`: first line at 1.25 em, the others at `line_height`.
pub fn packet_text_block_height(lines: &[String], font_size: f64, line_height: f64) -> f64 {
    font_size * 1.25 + (lines.len() as f64 - 1.0).max(0.0) * line_height
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(text: &str, width: f64, size: f64) -> Vec<String> {
        wrap_packet_text(text, width, size).unwrap()
    }

    #[test]
    fn widths_are_the_sum_of_em_advances_times_the_size() {
        assert_eq!(measure_text_width("", 10.0), 0.0);
        assert_eq!(measure_text_width(" ", 10.0), 3.0);
        assert!((measure_text_width("MM", 10.0) - 18.08).abs() < 1e-12);
        // Wide glyphs are 1 em, other non-ASCII 0.72 em.
        assert_eq!(measure_text_width("日本", 1.0), 2.0);
        assert_eq!(measure_text_width("かな", 1.0), 2.0);
        assert_eq!(measure_text_width("éü", 1.0), 1.44);
        assert_eq!(glyph_em('\u{7f}'), 0.72);
        assert_eq!(glyph_em('~'), 0.625);
    }

    #[test]
    fn the_measurer_matches_the_free_function() {
        let m = WireglyphMeasurer;
        assert_eq!(
            m.width("Reserved", 9.5, 700),
            measure_text_width("Reserved", 9.5)
        );
        assert_eq!(m.total_advance("ab"), glyph_em('a') + glyph_em('b'));
    }

    #[test]
    fn tokens_stay_whole_and_long_tokens_break_by_character() {
        assert_eq!(wrap("UNDERRUN", 60.0, 28.0), ["UN", "DER", "RU", "N"]);
        assert_eq!(wrap("a bit[12-0] b", 1000.0, 10.0), ["a bit[12-0] b"]);
        // A token that fits on its own moves to the next line as a whole.
        assert_eq!(wrap("aaaa bit[12-0]", 50.0, 10.0), ["aaaa ", "bit[12-0]"]);
        assert_eq!(wrap("", 50.0, 8.0), [""]);
        assert_eq!(wrap("a\r\nb\rc\nd", 50.0, 8.0), ["a", "b", "c", "d"]);
        assert_eq!(wrap("a\n\nb", 50.0, 8.0), ["a", "", "b"]);
    }

    #[test]
    fn spaces_are_dropped_at_line_starts_and_breaks() {
        // The space that ended a line stays at its end, as in the original.
        assert_eq!(
            wrap("word1 word2 word3", 45.0, 10.0),
            ["word1 ", "word2 ", "word3"]
        );
        assert_eq!(wrap("   x", 100.0, 10.0), ["x"]);
        assert_eq!(wrap("x\u{3000}y", 100.0, 10.0), ["x\u{3000}y"]);
    }

    #[test]
    fn a_box_without_room_for_one_glyph_is_an_error() {
        for (w, s) in [
            (5.0, 10.0),
            (f64::NAN, 10.0),
            (50.0, 0.0),
            (50.0, f64::INFINITY),
            (-1.0, 8.0),
        ] {
            let e = wrap_packet_text("x", w, s).unwrap_err();
            assert_eq!(e.code, None);
            assert!(e.message.starts_with("PKT_E_TEXT_WIDTH: "), "{}", e.message);
        }
        assert!(wrap_packet_text("x", 6.0, 10.0).is_ok());
    }

    #[test]
    fn fit_then_wrap_shrinks_before_it_wraps() {
        let fit = fit_then_wrap("Identification", 200.0, 9.5, 6.0).unwrap();
        assert_eq!(
            (fit.lines, fit.font_size),
            (vec!["Identification".to_owned()], 9.5)
        );
        let fit = fit_then_wrap("Identification", 60.0, 9.5, 6.0).unwrap();
        assert_eq!(fit.lines, ["Identification"]);
        assert!(
            fit.font_size < 9.5 && fit.font_size >= 6.0,
            "{}",
            fit.font_size
        );
        assert!(measure_text_width("Identification", fit.font_size) <= 60.0);
        let fit = fit_then_wrap("Identification", 40.0, 9.5, 6.0).unwrap();
        assert_eq!(
            (fit.lines, fit.font_size),
            (vec!["Identificatio".to_owned(), "n".to_owned()], 6.0)
        );
        // The floor is never above the authored size.
        let fit = fit_then_wrap("Identification", 20.0, 5.0, 8.0).unwrap();
        assert_eq!(fit.font_size, 5.0);
    }

    #[test]
    fn box_widths_and_block_heights() {
        assert_eq!(text_box_width(100.0, 10.0, 20.0), 80.0);
        assert_eq!(text_box_width(25.0, 10.0, 20.0), 25.0);
        let lines = |n: usize| vec![String::new(); n];
        assert_eq!(packet_text_block_height(&lines(0), 10.0, 14.0), 12.5);
        assert_eq!(packet_text_block_height(&lines(1), 10.0, 14.0), 12.5);
        assert_eq!(packet_text_block_height(&lines(3), 10.0, 14.0), 40.5);
    }

    #[test]
    fn the_run_table_covers_every_code_point() {
        let table = glyph_em_table();
        assert_eq!(table.get('A'), Some(0.68));
        assert_eq!(table.get('日'), Some(1.0));
        assert_eq!(table.get('\u{10FFFF}'), Some(0.72));
    }
}
