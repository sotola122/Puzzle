// Ported from Wireglyph (not publicly available) src/normalize/packet.ts (MIT, Copyright (c) sotola122)
//
//! The packet normaliser: byte ranges resolved, fields grouped into display
//! lines by `wrap`, detail panels and connectors attached to the line group of
//! their field. No coordinates are computed.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::ast::{
    ByteRange, PacketDslAst, PacketDslDiagnostic, PacketFieldAst, PacketPreset, Wrap,
};
use crate::codes;
use crate::js;
use puzzle_dsl_core::js_number;

/// `parseByteRangeStrict`'s pattern: the validator has already accepted it.
static BYTE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?:(?i-u:byte|b))([0-9]+)(?:-([0-9]+))?$"));
static BIT_RANGE_SPAN: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^bit\[([0-9]+)-([0-9]+)\]$"));
static BIT_SINGLE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^bit\[[0-9]+\]$"));
static BIT_LOCAL: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?i-u:b)([0-9]+)(?:-(?i-u:b)?([0-9]+))?$"));

/// `STANDARD_PRESETS`.
pub fn standard_presets() -> BTreeMap<String, PacketPreset> {
    let preset = |fill: &str, stroke: &str, text: &str| PacketPreset {
        fill: fill.to_owned(),
        stroke: stroke.to_owned(),
        text: text.to_owned(),
    };
    [
        ("accent", preset("#e3f2fd", "#1976d2", "#0d47a1")),
        ("data", preset("#f5f5f5", "#616161", "#212121")),
        ("muted", preset("#fafafa", "#bdbdbd", "#757575")),
        ("fixed", preset("#fff8e1", "#f9a825", "#e65100")),
        ("note", preset("#e8f5e9", "#388e3c", "#1b5e20")),
        ("warn", preset("#fff3e0", "#f57c00", "#bf360c")),
        ("error", preset("#fce4ec", "#d32f2f", "#c62828")),
        ("blank", preset("#ffffff", "#e0e0e0", "#212121")),
    ]
    .into_iter()
    .map(|(name, preset)| (name.to_owned(), preset))
    .collect()
}

/// A field with its resolved byte range (`NormalizedField`).
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedField {
    /// Index of the source field in the AST.
    pub source_field: usize,
    pub byte_range: ByteRange,
    pub size: f64,
    pub label: String,
    pub value: Option<String>,
    pub preset_name: String,
}

/// A resolved bit entry (`NormalizedBit`).
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedBit {
    pub bit_label: String,
    /// Width in bits where the notation defines it.
    pub width: Option<f64>,
    pub label: String,
    pub value: Option<String>,
    pub role: String,
    pub preset_name: String,
}

/// Visual kind of a detail panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailKind {
    Detail,
    Stack,
    Grid,
}

/// A detail panel attached to a field (`NormalizedDetail`).
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedDetail {
    pub source_range: String,
    pub detail_range: String,
    pub bits: Vec<NormalizedBit>,
    pub kind: DetailKind,
}

/// Connector line style (`NormalizedConnector`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorStyle {
    Solid,
    Dotted,
    Dashed,
}

/// The connector of a line group (`NormalizedConnector`).
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedConnector {
    pub source_range: String,
    pub kind: ConnectorStyle,
}

/// One display line after wrapping (`NormalizedLineGroup`).
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedLineGroup {
    pub line_range: String,
    pub byte_range: ByteRange,
    /// Indices into [`NormalizedPacket::byte_ranges`].
    pub fields: Vec<usize>,
    pub details: Vec<NormalizedDetail>,
    pub connector: Option<NormalizedConnector>,
}

/// `NormalizedPacket`.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedPacket<'a> {
    pub ast: &'a PacketDslAst,
    pub byte_ranges: Vec<NormalizedField>,
    pub line_groups: Vec<NormalizedLineGroup>,
    pub presets: BTreeMap<String, PacketPreset>,
}

/// `normalizePacket`: the normalised model of a validated AST. Warnings (long
/// labels) are appended to `diagnostics`.
pub fn normalize_packet<'a>(
    ast: &'a PacketDslAst,
    diagnostics: &mut Vec<PacketDslDiagnostic>,
) -> NormalizedPacket<'a> {
    let byte_ranges: Vec<NormalizedField> = ast
        .fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let range = parse_byte_range_strict(&field.range);
            NormalizedField {
                source_field: index,
                byte_range: range,
                size: range.end - range.start + 1.0,
                label: field.label.clone(),
                value: field.value.clone(),
                preset_name: field.preset.clone(),
            }
        })
        .collect();

    let mut line_groups = build_line_groups(ast, &byte_ranges);
    assign_details(ast, &byte_ranges, &mut line_groups);

    let mut presets = standard_presets();
    if let Some(custom) = ast.presets.as_ref().filter(|p| !p.is_empty()) {
        presets.extend(custom.clone());
    }

    for field in &ast.fields {
        // JavaScript's `length` counts UTF-16 code units.
        let length = js::utf16_len(&field.label);
        if length > 30 {
            diagnostics.push(PacketDslDiagnostic::warning(
                codes::PKT_W202,
                ast.block_index,
                field.source_position.line,
                format!(
                    "Field label \"{}\" exceeds recommended 30 character limit ({length} chars)",
                    field.label
                ),
                None,
            ));
        }
    }

    NormalizedPacket {
        ast,
        byte_ranges,
        line_groups,
        presets,
    }
}

/// The range of a field the validator accepted. A range it did not accept
/// resolves to `B0` and is never reached through the public pipeline.
fn parse_byte_range_strict(range: &str) -> ByteRange {
    match BYTE_RANGE.captures(range) {
        Some(m) => {
            let start = js::parse_int(&m[1]);
            let end = m.get(2).map_or(start, |g| js::parse_int(g.as_str()));
            ByteRange { start, end }
        }
        None => ByteRange {
            start: 0.0,
            end: 0.0,
        },
    }
}

fn ranges_overlap(a: ByteRange, b: ByteRange) -> bool {
    a.start <= b.end && b.start <= a.end
}

fn build_line_groups(ast: &PacketDslAst, fields: &[NormalizedField]) -> Vec<NormalizedLineGroup> {
    let all: Vec<usize> = (0..fields.len()).collect();
    let wrap = match ast.wrap {
        None | Some(Wrap::None) => {
            return vec![NormalizedLineGroup {
                line_range: format!("B1-{}", js_number(ast.cols)),
                byte_range: ByteRange {
                    start: 1.0,
                    end: ast.cols,
                },
                fields: all,
                details: Vec::new(),
                connector: None,
            }];
        }
        Some(Wrap::Columns(wrap)) => wrap,
    };
    let group_count = (ast.cols / wrap).ceil();
    let mut groups = Vec::new();
    let mut i = 0.0;
    while i < group_count {
        let start = i * wrap + 1.0;
        let end = ((i + 1.0) * wrap).min(ast.cols);
        let span = ByteRange { start, end };
        groups.push(NormalizedLineGroup {
            line_range: format!("B{}-{}", js_number(start), js_number(end)),
            byte_range: span,
            fields: (0..fields.len())
                .filter(|&f| ranges_overlap(fields[f].byte_range, span))
                .collect(),
            details: Vec::new(),
            connector: None,
        });
        i += 1.0;
    }
    groups
}

fn assign_details(
    ast: &PacketDslAst,
    fields: &[NormalizedField],
    line_groups: &mut [NormalizedLineGroup],
) {
    for (field, normalized) in ast.fields.iter().zip(fields) {
        // No bits, or `bitsView: none`: no detail panel.
        if field.bits.as_ref().is_none_or(std::vec::Vec::is_empty)
            || field.bits_view.as_deref() == Some("none")
        {
            continue;
        }
        let detail_range = field
            .detail_range
            .clone()
            .unwrap_or_else(|| field.range.clone());
        let Some(group) = line_groups
            .iter_mut()
            .find(|group| ranges_overlap(normalized.byte_range, group.byte_range))
        else {
            continue;
        };
        let kind = match field.bits_view.as_deref() {
            Some("stack") => DetailKind::Stack,
            Some("grid") => DetailKind::Grid,
            _ => DetailKind::Detail,
        };
        group.details.push(NormalizedDetail {
            source_range: field.range.clone(),
            detail_range,
            bits: normalize_bits(field),
            kind,
        });
        if field.connector.as_deref() != Some("none") {
            group.connector = Some(NormalizedConnector {
                source_range: field.range.clone(),
                kind: match field.connector.as_deref() {
                    Some("dotted") => ConnectorStyle::Dotted,
                    Some("dashed") => ConnectorStyle::Dashed,
                    _ => ConnectorStyle::Solid,
                },
            });
        }
    }
}

fn normalize_bits(field: &PacketFieldAst) -> Vec<NormalizedBit> {
    field
        .bits
        .iter()
        .flatten()
        .map(|bit| NormalizedBit {
            bit_label: bit.bit_range.clone(),
            width: parse_bit_width(&bit.bit_range),
            label: bit.label.clone(),
            value: bit.value.clone(),
            role: bit.role.clone(),
            preset_name: bit.preset.clone(),
        })
        .collect()
}

/// The width in bits of a bit range notation, `None` for cross-byte forms:
/// `b7` is 1, `b0-b3` and `b0-3` are 4, `bit[15-1]` is 15, `bit[0]` is 1.
fn parse_bit_width(bit_range: &str) -> Option<f64> {
    if let Some(m) = BIT_RANGE_SPAN.captures(bit_range) {
        let (start, end) = (js::parse_int(&m[1]), js::parse_int(&m[2]));
        return Some((start - end).abs() + 1.0);
    }
    if BIT_SINGLE.is_match(bit_range) {
        return Some(1.0);
    }
    let m = BIT_LOCAL.captures(bit_range)?;
    match m.get(2) {
        None => Some(1.0),
        Some(end) => Some((js::parse_int(&m[1]) - js::parse_int(end.as_str())).abs() + 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::packet::parse_packet_dsl;

    fn normalize(source: &str) -> (PacketDslAst, Vec<PacketDslDiagnostic>) {
        let mut parse = Vec::new();
        let ast = parse_packet_dsl(source, 0, 1, &mut parse);
        let mut diagnostics = Vec::new();
        normalize_packet(&ast, &mut diagnostics);
        (ast, diagnostics)
    }

    #[test]
    fn bit_widths_follow_the_notation() {
        for (range, width) in [
            ("b7", Some(1.0)),
            ("B7", Some(1.0)),
            ("b0-b3", Some(4.0)),
            ("b0-3", Some(4.0)),
            ("b3-b0", Some(4.0)),
            ("bit[15-1]", Some(15.0)),
            ("bit[0]", Some(1.0)),
            ("B1.b5", None),
            ("B15.b7-B16.b1", None),
            ("free", None),
        ] {
            assert_eq!(parse_bit_width(range), width, "{range}");
        }
    }

    #[test]
    fn wrap_splits_fields_into_line_groups_and_attaches_details() {
        let source = "title: T\ncols: 32\nwrap: 16\nB1-8: A @data role=a\n  connector: dashed\n  bits:\n    b0: x @data role=x\nB9-24: B\nB25-32: C @data role=c\n  connector: none\n  bits:\n    b0: y";
        let mut parse = Vec::new();
        let ast = parse_packet_dsl(source, 0, 1, &mut parse);
        let mut diagnostics = Vec::new();
        let normalized = normalize_packet(&ast, &mut diagnostics);
        let groups: Vec<_> = normalized
            .line_groups
            .iter()
            .map(|g| (g.line_range.as_str(), g.fields.clone(), g.details.len()))
            .collect();
        assert_eq!(
            groups,
            [("B1-16", vec![0, 1], 1), ("B17-32", vec![1, 2], 1)]
        );
        let first = &normalized.line_groups[0];
        assert_eq!(first.details[0].kind, DetailKind::Detail);
        assert_eq!(first.details[0].detail_range, "B1-8");
        assert_eq!(
            first.connector,
            Some(NormalizedConnector {
                source_range: "B1-8".into(),
                kind: ConnectorStyle::Dashed
            })
        );
        // `connector: none` leaves the group without a connector.
        assert!(normalized.line_groups[1].connector.is_none());
        assert_eq!(normalized.byte_ranges[1].size, 16.0);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn without_wrap_there_is_one_group() {
        let (ast, _) = normalize("title: T\ncols: 8\nB1-8: A");
        let mut d = Vec::new();
        let n = normalize_packet(&ast, &mut d);
        assert_eq!(n.line_groups.len(), 1);
        assert_eq!(n.line_groups[0].line_range, "B1-8");
        assert_eq!(n.presets.len(), 8);
    }

    #[test]
    fn long_labels_warn_with_the_utf16_length() {
        let long = "x".repeat(31);
        let (_, d) = normalize(&format!(
            "title: T\ncols: 1\nB1: {long}\nB2: {}",
            "\u{1f600}".repeat(16)
        ));
        assert_eq!(d.len(), 2);
        assert_eq!(
            d[0].message,
            format!("Field label \"{long}\" exceeds recommended 30 character limit (31 chars)")
        );
        // 16 emoji are 32 UTF-16 code units.
        assert!(d[1].message.ends_with("(32 chars)"), "{}", d[1].message);
        assert_eq!((d[0].line, d[1].line), (3, 4));
    }

    #[test]
    fn a_detail_view_of_a_field_outside_every_group_is_dropped() {
        let (ast, _) = normalize("title: T\ncols: 8\nwrap: 8\nB9-10: A\n  bits:\n    b0: x");
        let mut d = Vec::new();
        let n = normalize_packet(&ast, &mut d);
        assert!(n.line_groups.iter().all(|g| g.details.is_empty()));
    }
}
