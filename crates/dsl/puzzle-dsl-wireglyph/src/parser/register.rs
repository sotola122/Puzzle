// Ported from Wireglyph (not publicly available) src/parser/register.ts (MIT, Copyright (c) sotola122)
//
//! The register map DSL.
//!
//! ```text
//! register
//! title: Control register
//! width: 16
//! offset: 0x40
//! [15:8] COUNT = 0x00 @accent role=count
//! [7]    ENABLE
//! ```
//!
//! A register map is parsed into the packet AST: bit `n` of a register of
//! `width` bits is column `width - n`, so the most significant bit is the
//! leftmost cell, and gaps are filled with `Reserved` fields.

use std::sync::LazyLock;

use regex::Regex;

use crate::ast::{PacketDslAst, PacketFieldAst, SourcePosition, Wrap};
use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::js::{self, SPACE_CLASS};
use puzzle_dsl_core::js_number;

static FIELD_RE: LazyLock<Regex> = LazyLock::new(|| {
    let s = SPACE_CLASS;
    puzzle_dsl_core::static_regex(&format!(
        r"^\[([0-9]+)(?::([0-9]+))?\][{s}]+([^@]+?)(?:[{s}]+=[{s}]+([^{s}]+))?(?:[{s}]+@([^{s}]+))?(?:[{s}]+role=([^{s}]+))?[{s}]*$"
    ))
});

static KIND_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    puzzle_dsl_core::static_regex(&format!(
        r"^[{SPACE_CLASS}]*(?i-u:register(?:map)?)[ \t]*\r?\n"
    ))
});

static RANGE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?i-u:b)([0-9]+)(?:-([0-9]+))?$"));

/// `RegisterMapParseResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct RegisterMapParseResult {
    pub ast: PacketDslAst,
    pub width: f64,
    pub offset: Option<String>,
    /// Whether the source has a `title:` line (the AST title defaults to `Register`).
    pub has_title: bool,
}

fn position(block_index: u32, line: u32) -> SourcePosition {
    SourcePosition {
        line,
        column: 0,
        block_index,
    }
}

/// Removes a leading `register` / `registermap` line (and the blank lines
/// before it). `stripKindHeader`.
pub fn strip_kind_header(source: &str) -> &str {
    match KIND_HEADER.find(source) {
        Some(header) => &source[header.end()..],
        None => source,
    }
}

/// The number of lines [`strip_kind_header`] removes: add it to the line
/// offset to keep diagnostics aligned with the original source.
pub fn kind_header_lines(source: &str) -> u32 {
    KIND_HEADER
        .find(source)
        .map_or(0, |header| header.as_str().matches('\n').count() as u32)
}

fn bit_size_label(bits: f64) -> String {
    if bits == 1.0 {
        "1 bit".to_owned()
    } else {
        format!("{} bits", js_number(bits))
    }
}

/// The start and end column of a `B<start>[-<end>]` range, 0 if it is none.
fn parse_range(range: &str) -> (f64, f64) {
    let Some(captures) = RANGE.captures(range) else {
        return (0.0, 0.0);
    };
    let start = js::parse_int(&captures[1]);
    let end = captures
        .get(2)
        .map_or(start, |end| js::parse_int(end.as_str()));
    (start, end)
}

fn reserved(block_index: u32, line: u32, start: f64, end: f64) -> PacketFieldAst {
    PacketFieldAst {
        source_position: position(block_index, line),
        range: if start == end {
            format!("B{}", js_number(start))
        } else {
            format!("B{}-{}", js_number(start), js_number(end))
        },
        label: "Reserved".to_owned(),
        value: None,
        preset: "muted".to_owned(),
        role: "rsvd".to_owned(),
        bits_view: None,
        detail_placement: None,
        detail_range: None,
        connector: None,
        size_label: Some(bit_size_label(end - start + 1.0)),
        bits_columns: None,
        bit_order: None,
        bits: None,
    }
}

fn fill_reserved_gaps(
    fields: &[PacketFieldAst],
    width: f64,
    block_index: u32,
    line: u32,
) -> Vec<PacketFieldAst> {
    let mut sorted: Vec<&PacketFieldAst> = fields.iter().collect();
    sorted.sort_by(|a, b| {
        let key = |f: &PacketFieldAst| parse_range(&f.range).0;
        key(a)
            .partial_cmp(&key(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut filled = Vec::new();
    let mut next = 1.0;
    for field in sorted {
        let (start, end) = parse_range(&field.range);
        if start > next {
            filled.push(reserved(block_index, line, next, start - 1.0));
        }
        filled.push(field.clone());
        next = end + 1.0;
    }
    if next <= width {
        filled.push(reserved(block_index, line, next, width));
    }
    filled
}

/// `parseRegisterMapDSL`. `block_index` and `line_offset` (the 1-based line of
/// the first line of the text after the kind header) are the original's
/// `context`.
pub fn parse_register_map_dsl(
    source: &str,
    block_index: u32,
    line_offset: u32,
) -> Result<RegisterMapParseResult, WireglyphError> {
    let text = strip_kind_header(source);
    let mut title = "Register".to_owned();
    let mut has_title = false;
    let mut meta: Option<String> = None;
    let mut width = 32.0;
    let mut offset: Option<String> = None;
    let mut fields: Vec<PacketFieldAst> = Vec::new();

    let text = text.replace("\r\n", "\n");
    for (i, raw) in text.split('\n').enumerate() {
        let trimmed = js::trim(raw);
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        let line = line_offset + i as u32;
        if let Some(rest) = js::after_key(trimmed, "title") {
            js::trim(rest).clone_into(&mut title);
            has_title = true;
            continue;
        }
        if let Some(rest) = js::after_key(trimmed, "meta") {
            meta = Some(js::trim(rest).to_owned());
            continue;
        }
        if let Some(rest) = js::after_key(trimmed, "width") {
            width = js::number(rest);
            continue;
        }
        if let Some(rest) = js::after_key(trimmed, "offset") {
            offset = Some(js::trim(rest).to_owned());
            continue;
        }
        let Some(m) = FIELD_RE.captures(trimmed) else {
            return Err(WireglyphError::coded(
                codes::WG_E_REGISTER_FIELD,
                format!("invalid field line: {trimmed}"),
                Some(line),
            ));
        };
        let msb = js::parse_int(&m[1]);
        let lsb = m.get(2).map_or(msb, |g| js::parse_int(g.as_str()));
        let hi = msb.max(lsb);
        let lo = msb.min(lsb);
        let label = js::trim(&m[3]).to_owned();
        let value = m.get(4).map(|g| g.as_str().to_owned());
        let preset = m.get(5).map_or("data", |g| g.as_str()).to_owned();
        let role = m.get(6).map_or("field", |g| g.as_str()).to_owned();
        let start = width - hi;
        let end = width - lo;
        if start < 1.0 || end > width {
            return Err(WireglyphError::coded(
                codes::WG_E_REGISTER_RANGE,
                format!(
                    "bit range [{}:{}] exceeds width {}",
                    js_number(hi),
                    js_number(lo),
                    js_number(width)
                ),
                Some(line),
            ));
        }
        fields.push(PacketFieldAst {
            source_position: position(block_index, line),
            range: if start == end {
                format!("B{}", js_number(start))
            } else {
                format!("B{}-{}", js_number(start), js_number(end))
            },
            label,
            value,
            preset,
            role,
            bits_view: None,
            detail_placement: None,
            detail_range: None,
            connector: None,
            size_label: Some(bit_size_label(end - start + 1.0)),
            bits_columns: None,
            bit_order: None,
            bits: None,
        });
    }

    let filled = fill_reserved_gaps(&fields, width, block_index, line_offset);

    if !(width.is_finite() && width.fract() == 0.0) || width <= 0.0 {
        return Err(WireglyphError::coded(
            codes::WG_E_REGISTER_WIDTH,
            "invalid width",
            None,
        ));
    }
    if fields.is_empty() {
        return Err(WireglyphError::coded(
            codes::WG_E_REGISTER_EMPTY,
            "no fields",
            None,
        ));
    }

    let meta_text = {
        let parts: Vec<String> = [
            meta.clone().filter(|m| !m.is_empty()),
            offset
                .as_ref()
                .filter(|o| !o.is_empty())
                .map(|o| format!("offset {o}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    };

    let ast = PacketDslAst {
        block_index,
        source_position: position(block_index, line_offset),
        title,
        meta: meta_text,
        cols: width,
        wrap: Some(Wrap::None),
        ruler: Some("field".to_owned()),
        numbering: Some("bit".to_owned()),
        diagram_renderer: Some("svg-parity".to_owned()),
        presets: None,
        fields: filled,
    };
    Ok(RegisterMapParseResult {
        ast,
        width,
        offset,
        has_title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<RegisterMapParseResult, WireglyphError> {
        parse_register_map_dsl(source, 0, 1)
    }

    fn ranges(r: &RegisterMapParseResult) -> Vec<(&str, &str, Option<&str>)> {
        r.ast
            .fields
            .iter()
            .map(|f| (f.range.as_str(), f.label.as_str(), f.size_label.as_deref()))
            .collect()
    }

    #[test]
    fn bits_become_columns_and_gaps_become_reserved() {
        let r = parse(
            "register\ntitle: Ctrl\nwidth: 16\noffset: 0x40\nmeta: M\n[15:12] A = 0xf @accent role=a\n[7] B\n[3:0] C",
        )
        .unwrap();
        assert_eq!(
            ranges(&r),
            [
                ("B1-4", "A", Some("4 bits")),
                ("B5-8", "Reserved", Some("4 bits")),
                ("B9", "B", Some("1 bit")),
                ("B10-12", "Reserved", Some("3 bits")),
                ("B13-16", "C", Some("4 bits")),
            ]
        );
        assert_eq!(r.ast.title, "Ctrl");
        assert!(r.has_title);
        assert_eq!(r.ast.meta.as_deref(), Some("M \u{b7} offset 0x40"));
        assert_eq!((r.ast.cols, r.width), (16.0, 16.0));
        assert_eq!(r.ast.numbering.as_deref(), Some("bit"));
        let a = &r.ast.fields[0];
        assert_eq!(
            (a.value.as_deref(), a.preset.as_str(), a.role.as_str()),
            (Some("0xf"), "accent", "a")
        );
        let reserved = &r.ast.fields[1];
        assert_eq!(
            (reserved.preset.as_str(), reserved.role.as_str()),
            ("muted", "rsvd")
        );
        assert_eq!(reserved.source_position.line, 1);
        // Defaults for a field without markers.
        let b = &r.ast.fields[2];
        assert_eq!((b.preset.as_str(), b.role.as_str()), ("data", "field"));
    }

    #[test]
    fn defaults_title_and_width_and_swapped_bit_order() {
        let r = parse("[0:7] Low to high").unwrap();
        assert_eq!(r.ast.title, "Register");
        assert!(!r.has_title);
        assert_eq!(r.width, 32.0);
        assert_eq!(r.ast.fields.len(), 2);
        assert_eq!(r.ast.fields[0].range, "B1-24");
        assert_eq!(r.ast.fields[1].range, "B25-32");
        assert_eq!(r.ast.fields[1].size_label.as_deref(), Some("8 bits"));
    }

    #[test]
    fn kind_header_shifts_line_numbers_by_the_stripped_lines() {
        let source = "\n\nregistermap  \r\n[7:0] X";
        assert_eq!(kind_header_lines(source), 3);
        assert_eq!(strip_kind_header(source), "[7:0] X");
        let r = parse_register_map_dsl(source, 0, 1 + kind_header_lines(source)).unwrap();
        assert_eq!(r.ast.fields[0].source_position.line, 4);
        // Without a newline after it the word is not a header.
        let e = parse("register").unwrap_err();
        assert_eq!(e.code, Some(codes::WG_E_REGISTER_FIELD));
        assert_eq!(e.message, "invalid field line: register");
    }

    #[test]
    fn errors_carry_code_message_and_line() {
        let cases = [
            (
                "width: 8\n[9:0] X",
                codes::WG_E_REGISTER_RANGE,
                "bit range [9:0] exceeds width 8",
                Some(2),
            ),
            (
                "width: 8\nnonsense",
                codes::WG_E_REGISTER_FIELD,
                "invalid field line: nonsense",
                Some(2),
            ),
            (
                "width: 8\n[3] a\n[ 4] b",
                codes::WG_E_REGISTER_FIELD,
                "invalid field line: [ 4] b",
                Some(3),
            ),
            (
                "width: 0\n[0] X",
                codes::WG_E_REGISTER_RANGE,
                "bit range [0:0] exceeds width 0",
                Some(2),
            ),
            (
                "width: abc",
                codes::WG_E_REGISTER_WIDTH,
                "invalid width",
                None,
            ),
            (
                "width: 2.5",
                codes::WG_E_REGISTER_WIDTH,
                "invalid width",
                None,
            ),
            ("title: only", codes::WG_E_REGISTER_EMPTY, "no fields", None),
        ];
        for (source, code, message, line) in cases {
            let e = parse(source).unwrap_err();
            assert_eq!(
                (e.code, e.message.as_str(), e.line),
                (Some(code), message, line),
                "{source:?}"
            );
        }
    }

    #[test]
    fn keys_are_case_insensitive_and_comments_are_skipped() {
        let r = parse("# c\n// c\nTITLE : T\nWidth:8\n[7:0] All").unwrap();
        assert_eq!((r.ast.title.as_str(), r.width), ("T", 8.0));
        assert_eq!(r.ast.fields.len(), 1);
        assert_eq!(r.ast.fields[0].range, "B1-8");
    }

    #[test]
    fn labels_stop_at_the_value_and_marker_suffixes() {
        let r = parse("width: 8\n[7:0] Long label here = 0x1f @note role=x").unwrap();
        let f = &r.ast.fields[0];
        assert_eq!(f.label, "Long label here");
        assert_eq!(f.value.as_deref(), Some("0x1f"));
        assert_eq!((f.preset.as_str(), f.role.as_str()), ("note", "x"));
    }
}
