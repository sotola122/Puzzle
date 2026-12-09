// Ported from Wireglyph (not publicly available) src/parser/dipsw.ts and src/parser/directives.ts (MIT, Copyright (c) sotola122)
//
//! The DIP switch DSL: a table of switch settings.
//!
//! ```text
//! dipsw
//! title: Boot mode
//! width: 4
//! switch: SW1-SW4
//! columns: Mode | Pattern | Note
//! 0b00_xx Internal flash
//! 0b01_xx External flash | Needs the adapter board
//! ```
//!
//! The `dipsw` header line is optional inside a fence. Directives (`title:`,
//! `width:`, `switch:`, `columns:`) apply wherever they appear. Every other
//! line is a pattern row: `0b<pattern> <label> [| <note>]`, where `0` is OFF,
//! `1` is ON, `x` is don't-care and `_` is ignored. The leftmost digit belongs
//! to the leftmost switch, the most significant bit.

use std::sync::LazyLock;

use regex::Regex;

use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::js::{self, SPACE_CLASS};
use puzzle_dsl_core::js_number;

/// The widest table: the number of switches.
pub const MAX_WIDTH: u32 = 12;

/// The title of a table without a `title:`.
pub const DEFAULT_TITLE: &str = "DIP switch";

/// `.` of a JavaScript regex: anything but a line terminator.
const DOT: &str = r"[^\n\r\x{2028}\x{2029}]";

static PATTERN_RE: LazyLock<Regex> = LazyLock::new(|| {
    let s = SPACE_CLASS;
    puzzle_dsl_core::static_regex(&format!(
        r"^(0[bB][01xX_]+)[{s}]+({DOT}+?)(?:[{s}]+\|[{s}]+({DOT}+))?$"
    ))
});

static SWITCH_RE: LazyLock<Regex> = LazyLock::new(|| {
    let s = SPACE_CLASS;
    puzzle_dsl_core::static_regex(&format!(
        r"^({DOT}*?)([0-9]+)[{s}]*-[{s}]*({DOT}*?)([0-9]+)$"
    ))
});

static COLUMN_SEPARATOR: LazyLock<Regex> = LazyLock::new(|| {
    let s = SPACE_CLASS;
    puzzle_dsl_core::static_regex(&format!(r"[{s}]+\|[{s}]+"))
});

/// The state of one switch in a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DipswCellState {
    On,
    Off,
    /// `x`: the switch does not matter.
    Any,
}

/// One setting (a pattern line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DipswRow {
    /// 1-based line of the pattern in the description.
    pub line: u32,
    /// Index 0 is the leftmost switch (bit `width - 1`).
    pub cells: Vec<DipswCellState>,
    /// Canonical form: `0b`, lowercase `x`, `_` every 4 digits from the right.
    pub pattern: String,
    pub label: String,
    pub note: Option<String>,
}

/// `DipswParseResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DipswParseResult {
    /// The `title:`, or [`DEFAULT_TITLE`].
    pub title: String,
    /// Whether the description has a non-empty `title:`.
    pub has_title: bool,
    pub width: u32,
    /// Left to right, `width` of them.
    pub switch_labels: Vec<String>,
    /// The headings of the setting, value and note columns.
    pub columns: [String; 3],
    pub rows: Vec<DipswRow>,
}

/// A non-blank, non-comment line with its 1-based line number.
struct SourceLine<'a> {
    text: &'a str,
    line: u32,
}

/// The text of the `key:` lines, last one wins.
#[derive(Default)]
struct Directives<'a> {
    title: Option<SourceLine<'a>>,
    width: Option<SourceLine<'a>>,
    switch: Option<SourceLine<'a>>,
    columns: Option<SourceLine<'a>>,
}

/// `contentLines`: the lines that are neither blank nor `//` or `#` comments.
/// A leading `dipsw` line is skipped where it stands, so every line number
/// still points at the author's line.
fn content_lines(source: &str, line_offset: u32) -> Vec<SourceLine<'_>> {
    let mut lines: Vec<SourceLine<'_>> = Vec::new();
    for (index, raw) in source.split('\n').enumerate() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let text = js::trim(raw);
        if text.is_empty() || text.starts_with("//") || text.starts_with('#') {
            continue;
        }
        if lines.is_empty() && text.eq_ignore_ascii_case("dipsw") {
            continue;
        }
        lines.push(SourceLine {
            text,
            line: line_offset + index as u32,
        });
    }
    lines
}

/// `splitDirectives`: the directives wherever they appear, and the other lines.
fn split_directives(lines: Vec<SourceLine<'_>>) -> (Directives<'_>, Vec<SourceLine<'_>>) {
    let mut directives = Directives::default();
    let mut body = Vec::new();
    for entry in lines {
        let slot = ["title", "width", "switch", "columns"]
            .into_iter()
            .find_map(|key| js::after_key(entry.text, key).map(|rest| (key, rest)));
        let Some((key, rest)) = slot else {
            body.push(entry);
            continue;
        };
        let value = Some(SourceLine {
            text: js::trim(rest),
            line: entry.line,
        });
        match key {
            "title" => directives.title = value,
            "width" => directives.width = value,
            "switch" => directives.switch = value,
            _ => directives.columns = value,
        }
    }
    (directives, body)
}

/// `0b` and the digits in groups of four from the right.
fn canonical_pattern(digits: &str) -> String {
    let chars: Vec<char> = digits.chars().collect();
    let first = chars.len() % 4;
    let mut groups: Vec<String> = Vec::new();
    if first > 0 {
        groups.push(chars[..first].iter().collect());
    }
    groups.extend(chars[first..].chunks(4).map(|group| group.iter().collect()));
    format!("0b{}", groups.join("_"))
}

fn error(code: &'static str, message: String, line: u32) -> WireglyphError {
    WireglyphError::coded(code, message, Some(line))
}

fn parse_width(entry: Option<&SourceLine<'_>>) -> Result<u32, WireglyphError> {
    let Some(entry) = entry else {
        return Ok(8);
    };
    let digits = !entry.text.is_empty() && entry.text.bytes().all(|b| b.is_ascii_digit());
    match entry.text.parse::<u32>() {
        Ok(width) if digits && (1..=MAX_WIDTH).contains(&width) => Ok(width),
        _ => Err(error(
            codes::WG_E_DIPSW_WIDTH,
            format!("width must be an integer from 1 to {MAX_WIDTH}"),
            entry.line,
        )),
    }
}

fn parse_switch_labels(
    entry: Option<&SourceLine<'_>>,
    width: u32,
) -> Result<Vec<String>, WireglyphError> {
    let Some(entry) = entry else {
        return Ok((1..=width).map(|n| format!("SW{n}")).collect());
    };
    let Some(m) = SWITCH_RE.captures(entry.text) else {
        return Err(error(
            codes::WG_E_DIPSW_SWITCH,
            format!(
                "invalid switch range: {} (expected <prefix><n>-<prefix><n>)",
                entry.text
            ),
            entry.line,
        ));
    };
    let prefix = js::trim(&m[1]);
    let end_prefix = js::trim(&m[3]);
    if prefix != end_prefix {
        return Err(error(
            codes::WG_E_DIPSW_SWITCH,
            format!(
                "switch range {} uses different prefixes \"{prefix}\" and \"{end_prefix}\"",
                entry.text
            ),
            entry.line,
        ));
    }
    let number = |text: &str| text.parse::<f64>().unwrap_or(f64::NAN);
    let (from, to) = (number(&m[2]), number(&m[4]));
    let count = (from - to).abs() + 1.0;
    if count != f64::from(width) {
        return Err(error(
            codes::WG_E_DIPSW_SWITCH,
            format!(
                "switch range {} has {} switches, width is {width}",
                entry.text,
                js_number(count)
            ),
            entry.line,
        ));
    }
    let step = if from <= to { 1.0 } else { -1.0 };
    Ok((0..width)
        .map(|i| format!("{prefix}{}", js_number(from + f64::from(i) * step)))
        .collect())
}

fn parse_columns(entry: Option<&SourceLine<'_>>) -> Result<[String; 3], WireglyphError> {
    let Some(entry) = entry else {
        return Ok(["Setting", "Value", "Note"].map(str::to_owned));
    };
    let names: Vec<&str> = COLUMN_SEPARATOR.split(entry.text).map(js::trim).collect();
    match names[..] {
        [a, b, c] if !a.is_empty() && !b.is_empty() && !c.is_empty() => {
            Ok([a, b, c].map(str::to_owned))
        }
        _ => Err(error(
            codes::WG_E_DIPSW_COLUMNS,
            format!(
                "columns must be three non-empty names separated by \" | \": {}",
                entry.text
            ),
            entry.line,
        )),
    }
}

fn parse_pattern_row(entry: &SourceLine<'_>, width: u32) -> Result<DipswRow, WireglyphError> {
    let Some(m) = PATTERN_RE.captures(entry.text) else {
        return Err(error(
            codes::WG_E_DIPSW_PATTERN,
            format!("invalid pattern line: {}", entry.text),
            entry.line,
        ));
    };
    let written = &m[1];
    let digits = written[2..].replace('_', "").to_lowercase();
    let count = digits.chars().count();
    if count != width as usize {
        return Err(error(
            codes::WG_E_DIPSW_PATTERN,
            format!("pattern {written} has {count} bits, width is {width}"),
            entry.line,
        ));
    }
    let cells = digits
        .chars()
        .map(|digit| match digit {
            'x' => DipswCellState::Any,
            '1' => DipswCellState::On,
            _ => DipswCellState::Off,
        })
        .collect();
    let note = m
        .get(3)
        .map(|g| js::trim(g.as_str()))
        .filter(|note| !note.is_empty())
        .map(str::to_owned);
    Ok(DipswRow {
        line: entry.line,
        cells,
        pattern: canonical_pattern(&digits),
        label: js::trim(&m[2]).to_owned(),
        note,
    })
}

/// `parseDipswDSL`. `line_offset` is the 1-based line of the first line of
/// `source`.
pub fn parse_dipsw_dsl(source: &str, line_offset: u32) -> Result<DipswParseResult, WireglyphError> {
    let (directives, body) = split_directives(content_lines(source, line_offset));
    let width = parse_width(directives.width.as_ref())?;
    let switch_labels = parse_switch_labels(directives.switch.as_ref(), width)?;
    let columns = parse_columns(directives.columns.as_ref())?;

    let mut rows = Vec::with_capacity(body.len());
    for entry in &body {
        if !entry
            .text
            .get(..2)
            .is_some_and(|head| head.eq_ignore_ascii_case("0b"))
        {
            return Err(error(
                codes::WG_E_DIPSW_LINE,
                format!("unrecognized line: {}", entry.text),
                entry.line,
            ));
        }
        rows.push(parse_pattern_row(entry, width)?);
    }
    if rows.is_empty() {
        return Err(WireglyphError::coded(
            codes::WG_E_DIPSW_EMPTY,
            "at least one pattern row is required",
            None,
        ));
    }

    let title = directives
        .title
        .map(|entry| entry.text)
        .filter(|title| !title.is_empty());
    Ok(DipswParseResult {
        has_title: title.is_some(),
        title: title.unwrap_or(DEFAULT_TITLE).to_owned(),
        width,
        switch_labels,
        columns,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use DipswCellState::{Any, Off, On};

    fn parse(source: &str) -> Result<DipswParseResult, WireglyphError> {
        parse_dipsw_dsl(source, 1)
    }

    fn failure(source: &str) -> (&'static str, String, Option<u32>) {
        let e = parse(source).unwrap_err();
        (e.code.unwrap(), e.message, e.line)
    }

    #[test]
    fn rows_become_cells_with_the_leftmost_switch_first() {
        let r = parse("width: 4\n0b10x1 Mixed | A note\n0b0000 Off\n").unwrap();
        assert_eq!(r.rows.len(), 2);
        assert_eq!(r.rows[0].cells, [On, Off, Any, On]);
        assert_eq!(r.rows[0].pattern, "0b10x1");
        assert_eq!(r.rows[0].label, "Mixed");
        assert_eq!(r.rows[0].note.as_deref(), Some("A note"));
        assert_eq!(r.rows[1].cells, [Off; 4]);
        assert_eq!(r.rows[1].note, None);
        assert_eq!((r.rows[0].line, r.rows[1].line), (2, 3));
    }

    #[test]
    fn defaults_are_eight_switches_and_plain_headings() {
        let r = parse("0b1010_0101 Pattern\n").unwrap();
        assert_eq!(r.width, 8);
        assert_eq!(r.title, "DIP switch");
        assert!(!r.has_title);
        assert_eq!(
            r.switch_labels,
            ["SW1", "SW2", "SW3", "SW4", "SW5", "SW6", "SW7", "SW8"]
        );
        assert_eq!(r.columns, ["Setting", "Value", "Note"]);
    }

    #[test]
    fn patterns_are_canonical_groups_of_four_from_the_right() {
        let r = parse("width: 5\n0b1_0X_x1 A\n0b1_0101 B").unwrap();
        assert_eq!(r.rows[0].pattern, "0b1_0xx1");
        assert_eq!(r.rows[1].pattern, "0b1_0101");
        let r = parse("width: 12\n0b1111_0000_xxxx A").unwrap();
        assert_eq!(r.rows[0].pattern, "0b1111_0000_xxxx");
        assert_eq!(canonical_pattern(""), "0b");
        assert_eq!(canonical_pattern("1"), "0b1");
        assert_eq!(canonical_pattern("12345"), "0b1_2345");
    }

    #[test]
    fn directives_apply_wherever_they_appear_and_keys_ignore_case() {
        let r = parse("dipsw\n0b01 Low\nTITLE : Selector\nWidth: 2\nswitch : S3 - S2\n").unwrap();
        assert_eq!(r.title, "Selector");
        assert!(r.has_title);
        assert_eq!(r.switch_labels, ["S3", "S2"]);
        assert_eq!(r.rows[0].line, 2);
    }

    #[test]
    fn the_kind_header_and_comments_do_not_shift_line_numbers() {
        let r = parse("\n// a comment\nDIPSW\n# another\nwidth: 2\n0b01 Low\n").unwrap();
        assert_eq!(r.rows[0].line, 6);
        let r = parse_dipsw_dsl("dipsw\nwidth: 2\n0b01 Low", 10).unwrap();
        assert_eq!(r.rows[0].line, 12);
    }

    #[test]
    fn switch_ranges_run_in_either_direction() {
        let r = parse("width: 4\nswitch: A3-A0\n0b0000 X").unwrap();
        assert_eq!(r.switch_labels, ["A3", "A2", "A1", "A0"]);
        let r = parse("width: 3\nswitch: SW 1 - SW 3\n0b000 X").unwrap();
        assert_eq!(r.switch_labels, ["SW1", "SW2", "SW3"]);
        let r = parse("width: 3\nswitch: 8-10\n0b000 X").unwrap();
        assert_eq!(r.switch_labels, ["8", "9", "10"]);
    }

    #[test]
    fn columns_are_three_names() {
        let r = parse("columns: Address | Pattern | Remark\n0b00000000 X").unwrap();
        assert_eq!(r.columns, ["Address", "Pattern", "Remark"]);
    }

    #[test]
    fn a_title_that_is_empty_counts_as_missing() {
        let r = parse("title:\n0b00000000 X").unwrap();
        assert_eq!(r.title, "DIP switch");
        assert!(!r.has_title);
    }

    #[test]
    fn notes_keep_later_bars_and_empty_notes_vanish() {
        let r = parse("width: 1\n0b1 A | B | C\n0b0 D |  ").unwrap();
        assert_eq!(r.rows[0].note.as_deref(), Some("B | C"));
        assert_eq!(r.rows[1].label, "D |");
        assert_eq!(r.rows[1].note, None);
    }

    #[test]
    fn width_errors() {
        for bad in ["0", "13", "abc", "", "-1", "4.5", "99999999999999999999"] {
            let (code, message, line) = failure(&format!("0b00000000 X\nwidth: {bad}"));
            assert_eq!(code, "WG_E_DIPSW_WIDTH", "{bad}");
            assert_eq!(message, "width must be an integer from 1 to 12");
            assert_eq!(line, Some(2));
        }
        assert!(parse("width: 12\n0b000000000000 X").is_ok());
        assert!(parse("width: 1\n0b0 X").is_ok());
    }

    #[test]
    fn switch_errors() {
        let (code, message, line) = failure("width: 2\nswitch: SW1\n0b00 X");
        assert_eq!(code, "WG_E_DIPSW_SWITCH");
        assert_eq!(
            message,
            "invalid switch range: SW1 (expected <prefix><n>-<prefix><n>)"
        );
        assert_eq!(line, Some(2));
        let (_, message, _) = failure("width: 2\nswitch: SW1-S2\n0b00 X");
        assert_eq!(
            message,
            "switch range SW1-S2 uses different prefixes \"SW\" and \"S\""
        );
        let (_, message, _) = failure("width: 3\nswitch: SW1-SW2\n0b000 X");
        assert_eq!(message, "switch range SW1-SW2 has 2 switches, width is 3");
    }

    #[test]
    fn column_errors() {
        for bad in ["A | B", "A | B | C | D", "A | | C", "A|B|C", ""] {
            let (code, message, line) = failure(&format!("columns: {bad}\n0b00000000 X"));
            assert_eq!(code, "WG_E_DIPSW_COLUMNS", "{bad:?}");
            assert_eq!(
                message,
                format!(
                    "columns must be three non-empty names separated by \" | \": {}",
                    bad.trim()
                )
            );
            assert_eq!(line, Some(1));
        }
    }

    #[test]
    fn pattern_errors() {
        let (code, message, line) = failure("width: 4\n0b101 Short");
        assert_eq!(code, "WG_E_DIPSW_PATTERN");
        assert_eq!(message, "pattern 0b101 has 3 bits, width is 4");
        assert_eq!(line, Some(2));
        let (_, message, _) = failure("width: 2\n0b1_0_1 Long");
        assert_eq!(message, "pattern 0b1_0_1 has 3 bits, width is 2");
        let (_, message, line) = failure("width: 2\n0b10");
        assert_eq!(message, "invalid pattern line: 0b10");
        assert_eq!(line, Some(2));
        let (_, message, _) = failure("width: 2\n0b12 Bad digit");
        assert_eq!(message, "invalid pattern line: 0b12 Bad digit");
        let (_, message, _) = failure("width: 2\n0b__ Nothing");
        assert_eq!(message, "pattern 0b__ has 0 bits, width is 2");
    }

    #[test]
    fn other_lines_are_errors_including_meta() {
        let (code, message, line) = failure("width: 2\nmeta: x\n0b00 X");
        assert_eq!(code, "WG_E_DIPSW_LINE");
        assert_eq!(message, "unrecognized line: meta: x");
        assert_eq!(line, Some(2));
        let (_, message, _) = failure("width: 1\n0b0 X\nSW1 on");
        assert_eq!(message, "unrecognized line: SW1 on");
    }

    #[test]
    fn a_table_needs_a_row() {
        let (code, message, line) = failure("dipsw\ntitle: Empty\n");
        assert_eq!(code, "WG_E_DIPSW_EMPTY");
        assert_eq!(message, "at least one pattern row is required");
        assert_eq!(line, None);
        assert_eq!(failure("").0, "WG_E_DIPSW_EMPTY");
    }

    #[test]
    fn directive_errors_come_before_row_errors() {
        let (code, ..) = failure("0b1 Bad row\nwidth: 99");
        assert_eq!(code, "WG_E_DIPSW_WIDTH");
    }

    #[test]
    fn crlf_lines_parse_like_lf() {
        let r = parse("dipsw\r\nwidth: 2\r\n0b01 Low | Note\r\n").unwrap();
        assert_eq!(r.rows[0].label, "Low");
        assert_eq!(r.rows[0].note.as_deref(), Some("Note"));
    }
}
