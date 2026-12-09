// Ported from Wireglyph (not publicly available) src/validate/packet.ts (MIT, Copyright (c) sotola122)
//
//! The semantic validator of the packet AST: required keys, byte ranges,
//! bits, presets and roles. Every finding keeps the order, code and message of
//! the original.

use std::sync::LazyLock;

use regex::Regex;

use crate::ast::{ByteRange, PacketDslAst, PacketDslDiagnostic, PacketFieldAst, Wrap};
use crate::codes;
use crate::js;
use puzzle_dsl_core::js_number;

const STANDARD_PRESETS: [&str; 8] = [
    "accent", "data", "muted", "fixed", "note", "warn", "error", "blank",
];

static BYTE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?:(?i-u:byte|b))([0-9]+)(?:-([0-9]+))?$"));
static ROLE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^[A-Za-z0-9]{1,16}$"));
static CROSS_BYTE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^B([0-9]+)\.b([0-9]+)-B([0-9]+)\.b([0-9]+)$"));
static BYTE_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^B([0-9]+)\.b([0-9]+)$"));
static ABSOLUTE_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^bit\[([0-9]+)(?:-([0-9]+))?\]$"));
static SIMPLE_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^b([0-9]+)(?:-b([0-9]+))?$"));

/// `B<n>` or `B<start>-<end>`, for messages. `formatRange`.
pub(crate) fn format_range(range: ByteRange) -> String {
    if range.start == range.end {
        format!("B{}", js_number(range.start))
    } else {
        format!("B{}-{}", js_number(range.start), js_number(range.end))
    }
}

/// `B1`, `B2-17`, `Byte3`, `Byte2-17` (case-insensitive): `None` if it is none of them.
pub(crate) fn parse_byte_range(range: &str) -> Option<ByteRange> {
    let m = BYTE_RANGE.captures(range)?;
    let start = js::parse_int(&m[1]);
    let end = m.get(2).map_or(start, |g| js::parse_int(g.as_str()));
    Some(ByteRange { start, end })
}

/// `validatePacketAst`: the diagnostics (errors and warnings) of `ast`; empty
/// if it is valid.
pub fn validate_packet_ast(ast: &PacketDslAst) -> Vec<PacketDslDiagnostic> {
    let mut out = Vec::new();
    let block = ast.block_index;
    let line = ast.source_position.line;
    let error = |code, line, message: String, excerpt: Option<String>| {
        PacketDslDiagnostic::error(code, block, line, message, excerpt)
    };

    // 1. Required keys.
    if ast.title.is_empty() || js::trim(&ast.title).is_empty() {
        out.push(error(
            codes::PKT_E302,
            line,
            "Packet title must not be empty".into(),
            None,
        ));
    }
    if ast.cols.is_nan() || ast.cols <= 0.0 {
        out.push(error(
            codes::PKT_E302,
            line,
            "cols must be a positive integer (> 0)".into(),
            None,
        ));
    }
    if ast.fields.is_empty() {
        out.push(error(
            codes::PKT_E302,
            line,
            "At least one field must be defined".into(),
            None,
        ));
    }
    // With invalid cols the range-dependent checks are skipped.
    let cols = if ast.cols > 0.0 { ast.cols } else { 0.0 };

    // 2. Diagram renderer.
    if let Some(renderer) = ast
        .diagram_renderer
        .as_deref()
        .filter(|r| *r != "svg-parity")
    {
        out.push(error(
            codes::PKT_E301,
            line,
            format!(
                "Invalid diagram renderer \"{renderer}\" \u{2014} must be \"svg-parity\" or omitted"
            ),
            Some(format!("diagramRenderer: {renderer}")),
        ));
    }

    // 3. Wrap.
    if let Some(Wrap::Columns(wrap)) = ast.wrap
        && ![8.0, 16.0, 32.0].contains(&wrap)
    {
        out.push(error(
            codes::PKT_E308,
            line,
            format!(
                "Invalid wrap value \"{}\" \u{2014} must be 8, 16, 32, or \"none\"",
                js_number(wrap)
            ),
            None,
        ));
    }

    // 4. Ruler.
    if let Some(ruler) = ast
        .ruler
        .as_deref()
        .filter(|r| !matches!(*r, "field" | "byte" | "none"))
    {
        out.push(error(
            codes::PKT_E308,
            line,
            format!(
                "Invalid ruler value \"{ruler}\" \u{2014} must be \"field\", \"byte\", or \"none\""
            ),
            None,
        ));
    }

    // 5-7. Field byte ranges.
    let parsed = parse_all_field_ranges(&ast.fields, block, cols, &mut out);
    let ranged: Vec<&ParsedFieldRange> = parsed.iter().filter(|p| p.range.is_some()).collect();
    if cols > 0.0 && !parsed.is_empty() {
        check_range_overlap(&ranged, block, &mut out);
        check_range_gap(&ranged, cols, block, &mut out);
        check_detail_range_cross_boundary(&ranged, ast.wrap, block, &mut out);
    }

    // 8. Custom presets.
    if ast.presets.is_some() {
        out.push(PacketDslDiagnostic::warning(
            codes::PKT_W205,
            block,
            line,
            "Custom presets are not supported in this version \u{2014} definitions will be ignored",
            None,
        ));
    }

    // 9. Presets.
    let has_custom_presets = ast.presets.as_ref().is_some_and(|p| !p.is_empty());
    for field in &ast.fields {
        if !field.preset.is_empty()
            && !STANDARD_PRESETS.contains(&field.preset.as_str())
            && !has_custom_presets
        {
            out.push(PacketDslDiagnostic::warning(
                codes::PKT_W202,
                block,
                field.source_position.line,
                format!(
                    "Referenced preset \"{}\" is not a standard preset \u{2014} custom presets may be defined",
                    field.preset
                ),
                None,
            ));
        }
    }

    // 10. Roles.
    for field in &ast.fields {
        if !ROLE.is_match(&field.role) {
            out.push(error(
                codes::PKT_E310,
                field.source_position.line,
                format!(
                    "Invalid role \"{}\" \u{2014} must match ^[A-Za-z0-9]{{1,16}}$",
                    field.role
                ),
                None,
            ));
        }
        for bit in field.bits.iter().flatten() {
            if !ROLE.is_match(&bit.role) {
                out.push(error(
                    codes::PKT_E310,
                    bit.source_position.line,
                    format!(
                        "Invalid role \"{}\" \u{2014} must match ^[A-Za-z0-9]{{1,16}}$",
                        bit.role
                    ),
                    None,
                ));
            }
        }
    }

    // 11. Bit ranges.
    for field in &ast.fields {
        validate_field_bit_ranges(field, block, field.source_position.line, &mut out);
    }

    // 12. bitsView.
    for field in &ast.fields {
        if let Some(view) = field
            .bits_view
            .as_deref()
            .filter(|v| !matches!(*v, "compact" | "detail" | "stack" | "grid" | "none"))
        {
            out.push(error(
                codes::PKT_E311,
                field.source_position.line,
                format!("Invalid bitsView \"{view}\" \u{2014} must be one of: compact, detail, stack, grid, none"),
                None,
            ));
        }
    }

    // 12. Connector.
    for field in &ast.fields {
        if let Some(connector) = field
            .connector
            .as_deref()
            .filter(|c| !matches!(*c, "solid" | "dotted" | "dashed" | "none"))
        {
            out.push(error(
                codes::PKT_E312,
                field.source_position.line,
                format!("Invalid connector \"{connector}\" \u{2014} must be one of: solid, dotted, dashed, none"),
                None,
            ));
        }
    }

    // 13. detailPlacement.
    for field in &ast.fields {
        if let Some(placement) = field.detail_placement.as_deref().filter(|p| *p != "below") {
            out.push(error(
                codes::PKT_E305,
                field.source_position.line,
                format!("Invalid detailPlacement \"{placement}\" \u{2014} must be \"below\""),
                None,
            ));
        }
    }

    // 15. Oversized line group. The original reports this one as a warning.
    if ast.wrap == Some(Wrap::None) && cols > 64.0 {
        out.push(PacketDslDiagnostic::warning(
            codes::PKT_E306,
            block,
            line,
            format!(
                "Line group with {} columns may be oversized \u{2014} consider setting wrap: 8, 16, or 32",
                js_number(cols)
            ),
            None,
        ));
    }

    out
}

/// A field with its range and detail range, `None` where invalid.
struct ParsedFieldRange<'a> {
    field: &'a PacketFieldAst,
    range: Option<ByteRange>,
    detail_range: Option<ByteRange>,
}

fn parse_all_field_ranges<'a>(
    fields: &'a [PacketFieldAst],
    block: u32,
    cols: f64,
    out: &mut Vec<PacketDslDiagnostic>,
) -> Vec<ParsedFieldRange<'a>> {
    let mut result = Vec::with_capacity(fields.len());
    for field in fields {
        let line = field.source_position.line;
        let mut range = None;
        match parse_byte_range(&field.range) {
            None => out.push(PacketDslDiagnostic::error(
                codes::PKT_E308,
                block,
                line,
                format!(
                    "Invalid byte range \"{}\" \u{2014} must match pattern B<num> or B<start>-<end>",
                    field.range
                ),
                None,
            )),
            Some(parsed) if parsed.end < parsed.start => out.push(PacketDslDiagnostic::error(
                codes::PKT_E308,
                block,
                line,
                format!(
                    "Invalid byte range \"{}\" \u{2014} end byte ({}) must be >= start byte ({})",
                    field.range,
                    js_number(parsed.end),
                    js_number(parsed.start)
                ),
                None,
            )),
            Some(parsed) if parsed.start < 1.0 || parsed.end > cols => {
                out.push(PacketDslDiagnostic::error(
                    codes::PKT_E308,
                    block,
                    line,
                    format!(
                        "Byte range \"{}\" is outside 1..{}",
                        field.range,
                        js_number(cols)
                    ),
                    None,
                ));
            }
            Some(parsed) => range = Some(parsed),
        }

        let mut detail_range = None;
        if let Some(text) = field.detail_range.as_deref().filter(|d| !d.is_empty()) {
            match parse_byte_range(text) {
                None => out.push(PacketDslDiagnostic::error(
                    codes::PKT_E305,
                    block,
                    line,
                    format!(
                        "Invalid detailRange \"{text}\" \u{2014} must match pattern B<num> or B<start>-<end>"
                    ),
                    None,
                )),
                Some(parsed) if parsed.end < parsed.start => out.push(PacketDslDiagnostic::error(
                    codes::PKT_E305,
                    block,
                    line,
                    format!(
                        "Invalid detailRange \"{text}\" \u{2014} end byte ({}) must be >= start byte ({})",
                        js_number(parsed.end),
                        js_number(parsed.start)
                    ),
                    None,
                )),
                Some(parsed) if parsed.start < 1.0 || parsed.end > cols => {
                    out.push(PacketDslDiagnostic::error(
                        codes::PKT_E305,
                        block,
                        line,
                        format!("detailRange \"{text}\" is outside 1..{}", js_number(cols)),
                        None,
                    ));
                }
                Some(parsed) => detail_range = Some(parsed),
            }
        }
        result.push(ParsedFieldRange {
            field,
            range,
            detail_range,
        });
    }
    result
}

fn ranges_overlap(a: ByteRange, b: ByteRange) -> bool {
    a.start <= b.end && b.start <= a.end
}

/// `PKT_E303`: overlapping main field ranges. A `detailRange` is a visual hint
/// and may overlap anything.
#[allow(clippy::expect_used, reason = "invariant: ranged")]
fn check_range_overlap(
    fields: &[&ParsedFieldRange],
    block: u32,
    out: &mut Vec<PacketDslDiagnostic>,
) {
    for (i, a) in fields.iter().enumerate() {
        for b in &fields[i + 1..] {
            let (ra, rb) = (a.range.expect("ranged"), b.range.expect("ranged"));
            if ranges_overlap(ra, rb) {
                out.push(PacketDslDiagnostic::error(
                    codes::PKT_E303,
                    block,
                    a.field.source_position.line,
                    format!(
                        "Byte range {} (field) overlaps with {} (field) at line {}",
                        format_range(ra),
                        format_range(rb),
                        b.field.source_position.line
                    ),
                    None,
                ));
            }
        }
    }
}

/// `PKT_E304`: the fields must cover `B1..B<cols>` without gaps.
#[allow(clippy::expect_used, reason = "invariant: ranged")]
fn check_range_gap(
    fields: &[&ParsedFieldRange],
    cols: f64,
    block: u32,
    out: &mut Vec<PacketDslDiagnostic>,
) {
    let Some(last) = fields.last() else {
        return;
    };
    let mut sorted: Vec<&&ParsedFieldRange> = fields.iter().collect();
    sorted.sort_by(|a, b| {
        a.range
            .expect("ranged")
            .start
            .partial_cmp(&b.range.expect("ranged").start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let first = sorted[0].range.expect("ranged");
    if first.start != 1.0 {
        out.push(PacketDslDiagnostic::error(
            codes::PKT_E304,
            block,
            sorted[0].field.source_position.line,
            format!(
                "Byte range gap: first field starts at {} but should start at B1",
                format_range(first)
            ),
            None,
        ));
        return;
    }
    let mut expected_next = first.end + 1.0;
    for current in &sorted[1..] {
        let range = current.range.expect("ranged");
        if range.start > expected_next {
            out.push(PacketDslDiagnostic::error(
                codes::PKT_E304,
                block,
                current.field.source_position.line,
                format!(
                    "Byte range gap: expected B{} but found {}",
                    js_number(expected_next),
                    format_range(range)
                ),
                None,
            ));
        }
        expected_next = expected_next.max(range.end + 1.0);
    }
    if expected_next <= cols {
        out.push(PacketDslDiagnostic::error(
            codes::PKT_E304,
            block,
            last.field.source_position.line,
            format!(
                "Byte range gap: fields cover up to B{} but cols={}",
                js_number(expected_next - 1.0),
                js_number(cols)
            ),
            None,
        ));
    }
}

/// `PKT_E305`: a detail range must stay inside one line group of `wrap` bytes.
#[allow(clippy::expect_used, reason = "invariant: ranged fields only")]
fn check_detail_range_cross_boundary(
    fields: &[&ParsedFieldRange],
    wrap: Option<Wrap>,
    block: u32,
    out: &mut Vec<PacketDslDiagnostic>,
) {
    let Some(Wrap::Columns(wrap)) = wrap else {
        return;
    };
    for parsed in fields {
        let has_detail = parsed.field.bits.as_ref().is_some_and(|b| !b.is_empty())
            && parsed.field.bits_view.as_deref() != Some("none");
        if parsed.detail_range.is_none() && !has_detail {
            continue;
        }
        let effective = parsed
            .detail_range
            .or(parsed.range)
            .expect("ranged fields only");
        let start_group = (effective.start / wrap).ceil();
        let end_group = (effective.end / wrap).ceil();
        if start_group != end_group {
            out.push(PacketDslDiagnostic::error(
                codes::PKT_E305,
                block,
                parsed.field.source_position.line,
                format!(
                    "detailRange {} crosses wrap:{} boundary (line-group {} to {})",
                    format_range(effective),
                    js_number(wrap),
                    js_number(start_group),
                    js_number(end_group)
                ),
                None,
            ));
        }
    }
}

/// A parsed bit range string.
struct BitRange {
    byte_start: Option<f64>,
    byte_end: Option<f64>,
    bit_start: f64,
    bit_end: f64,
}

/// `b7`, `b0-b3`, `bit[15-1]`, `bit[0]`, `B15.b7-B16.b1`, `B1.b5`.
fn parse_bit_range_string(range: &str) -> Option<BitRange> {
    let int = |m: &regex::Captures, i: usize| js::parse_int(&m[i]);
    if let Some(m) = CROSS_BYTE.captures(range) {
        return Some(BitRange {
            byte_start: Some(int(&m, 1)),
            bit_start: int(&m, 2),
            byte_end: Some(int(&m, 3)),
            bit_end: int(&m, 4),
        });
    }
    if let Some(m) = BYTE_BIT.captures(range) {
        let (byte, bit) = (int(&m, 1), int(&m, 2));
        return Some(BitRange {
            byte_start: Some(byte),
            bit_start: bit,
            byte_end: Some(byte),
            bit_end: bit,
        });
    }
    for pattern in [&ABSOLUTE_BIT, &SIMPLE_BIT] {
        if let Some(m) = pattern.captures(range) {
            let start = int(&m, 1);
            let end = m.get(2).map_or(start, |g| js::parse_int(g.as_str()));
            return Some(BitRange {
                byte_start: None,
                byte_end: None,
                bit_start: start.min(end),
                bit_end: start.max(end),
            });
        }
    }
    None
}

/// PKT_E314-E317 for the bit entries of one field.
fn validate_field_bit_ranges(
    field: &PacketFieldAst,
    block: u32,
    line: u32,
    out: &mut Vec<PacketDslDiagnostic>,
) {
    let Some(bits) = field.bits.as_ref().filter(|b| !b.is_empty()) else {
        return;
    };
    let field_range = parse_byte_range(&field.range);
    let error =
        |code, message: String| PacketDslDiagnostic::error(code, block, line, message, None);

    for bit in bits {
        let text = &bit.bit_range;
        let Some(parsed) = parse_bit_range_string(text) else {
            continue;
        };
        for byte in [parsed.byte_start, parsed.byte_end].into_iter().flatten() {
            if byte < 1.0 {
                out.push(error(
                    codes::PKT_E315,
                    format!(
                        "Invalid byte index {} in bit range \"{text}\" \u{2014} byte must be >= 1",
                        js_number(byte)
                    ),
                ));
            }
        }

        // Bit indices are 0-7 for `bN` and `Bx.bN`; `bit[N]` allows any N >= 0.
        if parsed.byte_start.is_some() || !text.starts_with("bit[") {
            for index in [parsed.bit_start, parsed.bit_end] {
                if !(0.0..=7.0).contains(&index) {
                    out.push(error(
                        codes::PKT_E314,
                        format!(
                            "Invalid bit index {} in bit range \"{text}\" \u{2014} bit must be 0-7",
                            js_number(index)
                        ),
                    ));
                }
            }
        }

        if let (Some(byte_start), Some(byte_end)) = (parsed.byte_start, parsed.byte_end) {
            if byte_start > byte_end {
                out.push(error(
                    codes::PKT_E316,
                    format!(
                        "Invalid bit range \"{text}\" \u{2014} start byte ({}) > end byte ({})",
                        js_number(byte_start),
                        js_number(byte_end)
                    ),
                ));
            } else if byte_start == byte_end && parsed.bit_start > parsed.bit_end {
                out.push(error(
                    codes::PKT_E316,
                    format!(
                        "Invalid bit range \"{text}\" \u{2014} start bit ({}) > end bit ({}) in same byte",
                        js_number(parsed.bit_start),
                        js_number(parsed.bit_end)
                    ),
                ));
            }
            if let Some(field_range) = field_range
                && (byte_start < field_range.start || byte_end > field_range.end)
            {
                out.push(error(
                    codes::PKT_E317,
                    format!(
                        "Bit range \"{text}\" exceeds field byte range {}",
                        format_range(field_range)
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::packet::parse_packet_dsl;
    use puzzle_diag::Severity;

    fn validate(source: &str) -> Vec<PacketDslDiagnostic> {
        let mut parse = Vec::new();
        let ast = parse_packet_dsl(source, 0, 1, &mut parse);
        assert!(parse.is_empty(), "{parse:?}");
        validate_packet_ast(&ast)
    }

    /// `(line, message)` of the first finding with `code`.
    fn first(source: &str, code: &str) -> (u32, String) {
        let d = validate(source);
        let found = d
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("{source:?}: {d:?}"));
        (found.line, found.message.clone())
    }

    const VALID: &str = "title: T\ncols: 8\nB1-4: A @data role=a\nB5-8: B @data role=b";

    #[test]
    fn a_valid_packet_has_no_findings() {
        assert!(validate(VALID).is_empty());
        assert!(
            validate("title: T\ncols: 4\nwrap: none\nruler: byte\nByte1-4: A @note role=x1")
                .is_empty()
        );
    }

    #[test]
    fn required_keys_and_ranges_are_checked_without_cols() {
        let d = validate("B1-4: A @data role=a\nB5-8: B @data role=b");
        let texts: Vec<_> = d
            .iter()
            .map(|d| (d.code, d.line, d.message.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("PKT_E302", 1, "Packet title must not be empty"),
                ("PKT_E302", 1, "cols must be a positive integer (> 0)"),
                ("PKT_E308", 1, "Byte range \"B1-4\" is outside 1..0"),
                ("PKT_E308", 2, "Byte range \"B5-8\" is outside 1..0"),
            ]
        );
        let d = validate("title: T\ncols: 4");
        assert_eq!(
            d.last().unwrap().message,
            "At least one field must be defined"
        );
        let d = validate("title:   \ncols: 4\nB1-4: A @data role=a");
        assert_eq!(d[0].message, "Packet title must not be empty");
    }

    #[test]
    fn range_errors_report_the_original_messages() {
        let cases = [
            (
                "title: T\ncols: 8\nB1-4: A @data role=a\nB3-8: B @data role=b",
                "PKT_E303",
                3,
                "Byte range B1-4 (field) overlaps with B3-8 (field) at line 4",
            ),
            (
                "title: T\ncols: 8\nB1-4: A @data role=a\nB6-8: B @data role=b",
                "PKT_E304",
                4,
                "Byte range gap: expected B5 but found B6-8",
            ),
            (
                "title: T\ncols: 8\nB2-8: A @data role=a",
                "PKT_E304",
                3,
                "Byte range gap: first field starts at B2-8 but should start at B1",
            ),
            (
                "title: T\ncols: 8\nB1-4: A @data role=a",
                "PKT_E304",
                3,
                "Byte range gap: fields cover up to B4 but cols=8",
            ),
            (
                "title: T\ncols: 8\nB5-2: A @data role=a\nB1-8: B @data role=b",
                "PKT_E308",
                3,
                "Invalid byte range \"B5-2\" \u{2014} end byte (2) must be >= start byte (5)",
            ),
            (
                "title: T\ncols: 8\nX1: A @data role=a\nB1-8: B @data role=b",
                "PKT_E308",
                3,
                "Invalid byte range \"X1\" \u{2014} must match pattern B<num> or B<start>-<end>",
            ),
            (
                "title: T\ncols: 8\nB1-8: A @data role=a\n  detailRange: B7-9",
                "PKT_E305",
                3,
                "detailRange \"B7-9\" is outside 1..8",
            ),
            (
                "title: T\ncols: 8\nB1-8: A @data role=a\n  detailRange: Q",
                "PKT_E305",
                3,
                "Invalid detailRange \"Q\" \u{2014} must match pattern B<num> or B<start>-<end>",
            ),
            (
                "title: T\ncols: 8\nB1-8: A @data role=a\n  detailRange: B5-2",
                "PKT_E305",
                3,
                "Invalid detailRange \"B5-2\" \u{2014} end byte (2) must be >= start byte (5)",
            ),
        ];
        for (source, code, line, message) in cases {
            assert_eq!(
                first(source, code),
                (line, message.to_owned()),
                "{source:?}"
            );
        }
    }

    #[test]
    fn the_gap_check_reports_every_gap_and_uses_the_last_field_for_the_tail() {
        let d = validate(
            "title: T\ncols: 16\nB9-10: C @data role=c\nB1-2: A @data role=a\nB5-6: B @data role=b",
        );
        let summary: Vec<_> = d.iter().map(|d| (d.line, d.message.as_str())).collect();
        assert_eq!(
            summary,
            [
                (5, "Byte range gap: expected B3 but found B5-6"),
                (3, "Byte range gap: expected B7 but found B9-10"),
                (5, "Byte range gap: fields cover up to B10 but cols=16"),
            ]
        );
    }

    #[test]
    fn wrap_ruler_and_renderer_are_validated() {
        let d = validate(
            "title: T\ncols: 8\nwrap: 12\nruler: grid\ndiagramRenderer: html-grid\nB1-8: A @data role=a",
        );
        let summary: Vec<_> = d
            .iter()
            .map(|d| (d.code, d.message.as_str(), d.source_excerpt.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "PKT_E301",
                    "Invalid diagram renderer \"html-grid\" \u{2014} must be \"svg-parity\" or omitted",
                    Some("diagramRenderer: html-grid")
                ),
                (
                    "PKT_E308",
                    "Invalid wrap value \"12\" \u{2014} must be 8, 16, 32, or \"none\"",
                    None
                ),
                (
                    "PKT_E308",
                    "Invalid ruler value \"grid\" \u{2014} must be \"field\", \"byte\", or \"none\"",
                    None
                ),
            ]
        );
        let d = validate("title: T\ncols: 8\nwrap: x\nB1-8: A @data role=a");
        assert_eq!(
            d[0].message,
            "Invalid wrap value \"NaN\" \u{2014} must be 8, 16, 32, or \"none\""
        );
    }

    #[test]
    fn detail_ranges_must_stay_in_one_line_group() {
        let d = validate(
            "title: T\ncols: 32\nwrap: 16\nB1-16: A @data role=a\nB17-32: B @data role=b\n  detailRange: B10-20",
        );
        assert_eq!(
            (d[0].code, d[0].line, d[0].message.as_str()),
            (
                "PKT_E305",
                5,
                "detailRange B10-20 crosses wrap:16 boundary (line-group 1 to 2)"
            )
        );
        // A field with bits is checked on its own range.
        let ok = "title: T\ncols: 32\nwrap: 16\nB1-16: A @data role=a\nB17-32: B @data role=b\n  bits:\n    b0: x @data role=x";
        assert!(validate(ok).is_empty());
        let none = "title: T\ncols: 32\nwrap: 16\nB1-32: A @data role=a\n  bitsView: none\n  bits:\n    b0: x @data role=x";
        assert!(validate(none).is_empty());
        let crossing =
            "title: T\ncols: 32\nwrap: 16\nB1-32: A @data role=a\n  bits:\n    b0: x @data role=x";
        let d = validate(crossing);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(
            d[0].message,
            "detailRange B1-32 crosses wrap:16 boundary (line-group 1 to 2)"
        );
    }

    #[test]
    fn roles_presets_views_and_connectors() {
        let d = validate(
            "title: T\ncols: 8\nB1-4: A @weird role=\n  bitsView: tabs\n  connector: wavy\n  detailPlacement: above\nB5-8: B @data role=toolongrolename123456\n  bits:\n    b0: x @data role=a-b",
        );
        let summary: Vec<_> = d.iter().map(|d| (d.code, d.line, d.severity)).collect();
        assert_eq!(
            summary,
            [
                ("PKT_W202", 3, Severity::Warning),
                ("PKT_E310", 3, Severity::Error),
                ("PKT_E310", 7, Severity::Error),
                ("PKT_E310", 9, Severity::Error),
                ("PKT_E311", 3, Severity::Error),
                ("PKT_E312", 3, Severity::Error),
                ("PKT_E305", 3, Severity::Error),
            ]
        );
        assert_eq!(
            d[0].message,
            "Referenced preset \"weird\" is not a standard preset \u{2014} custom presets may be defined"
        );
        assert_eq!(
            d[1].message,
            "Invalid role \"\" \u{2014} must match ^[A-Za-z0-9]{1,16}$"
        );
        assert_eq!(
            d[4].message,
            "Invalid bitsView \"tabs\" \u{2014} must be one of: compact, detail, stack, grid, none"
        );
        assert_eq!(
            d[5].message,
            "Invalid connector \"wavy\" \u{2014} must be one of: solid, dotted, dashed, none"
        );
        assert_eq!(
            d[6].message,
            "Invalid detailPlacement \"above\" \u{2014} must be \"below\""
        );
    }

    #[test]
    fn bit_ranges_are_checked_against_the_field() {
        let source = "title: T\ncols: 8\nB1-2: A @data role=a\n  bits:\n    b9: a @data role=x\n    b3-b1: b @data role=x\n    B1.b8-B2.b0: c @data role=x\n    B2.b3-B1.b1: d @data role=x\n    B1.b5-B1.b2: e @data role=x\n    B3.b1: f @data role=x\n    B0.b1: g @data role=x\n    bit[40]: h @data role=x\n    bit[2-9]: i @data role=x\n    free: j @data role=x\nB3-8: B @data role=b";
        let d = validate(source);
        let summary: Vec<_> = d.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(
            summary,
            [
                "Invalid bit index 9 in bit range \"b9\" \u{2014} bit must be 0-7",
                "Invalid bit index 9 in bit range \"b9\" \u{2014} bit must be 0-7",
                "Invalid bit index 8 in bit range \"B1.b8-B2.b0\" \u{2014} bit must be 0-7",
                "Invalid bit range \"B2.b3-B1.b1\" \u{2014} start byte (2) > end byte (1)",
                "Invalid bit range \"B1.b5-B1.b2\" \u{2014} start bit (5) > end bit (2) in same byte",
                "Bit range \"B3.b1\" exceeds field byte range B1-2",
                "Invalid byte index 0 in bit range \"B0.b1\" \u{2014} byte must be >= 1",
                "Invalid byte index 0 in bit range \"B0.b1\" \u{2014} byte must be >= 1",
                "Bit range \"B0.b1\" exceeds field byte range B1-2",
            ]
        );
        assert!(d.iter().all(|d| d.line == 3));
        assert_eq!(d[0].code, "PKT_E314");
        assert_eq!(d[3].code, "PKT_E316");
    }

    #[test]
    fn wide_unwrapped_packets_get_a_warning_that_keeps_the_e306_code() {
        let d = validate("title: T\ncols: 65\nwrap: none\nB1-65: A @data role=a");
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].code, d[0].severity), ("PKT_E306", Severity::Warning));
        assert_eq!(
            d[0].message,
            "Line group with 65 columns may be oversized \u{2014} consider setting wrap: 8, 16, or 32"
        );
        assert!(validate("title: T\ncols: 64\nwrap: none\nB1-64: A @data role=a").is_empty());
    }

    #[test]
    fn custom_presets_are_reported_once_and_silence_preset_warnings() {
        let mut parse = Vec::new();
        let mut ast = parse_packet_dsl("title: T\ncols: 1\nB1: A @mine role=a", 0, 1, &mut parse);
        assert_eq!(validate_packet_ast(&ast).len(), 1);
        ast.presets = Some(
            [(
                "mine".to_owned(),
                crate::ast::PacketPreset {
                    fill: "#fff".into(),
                    stroke: "#000".into(),
                    text: "#000".into(),
                },
            )]
            .into(),
        );
        let d = validate_packet_ast(&ast);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].code, d[0].severity), ("PKT_W205", Severity::Warning));
    }
}
