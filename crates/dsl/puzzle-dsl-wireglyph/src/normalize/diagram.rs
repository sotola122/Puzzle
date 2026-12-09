// Ported from Wireglyph (not publicly available) src/normalize/packet-diagram.ts (MIT, Copyright (c) sotola122)
//
//! The adapter from the normalised packet to the diagram model the layout reads.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use regex::Regex;

use super::packet::{ConnectorStyle, DetailKind, NormalizedBit, NormalizedPacket};
use crate::ast::{ByteRange, PacketDslAst};
use crate::diagnostics::WireglyphError;
use crate::js;
use crate::model::{
    BitsView, ConnectorKind, NormalizedPacketBit, NormalizedPacketDetail, NormalizedPacketDiagram,
    NormalizedPacketField, PresetName,
};
use puzzle_dsl_core::js_number;

static BYTE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?:(?i-u:byte|b))([0-9]+)(?:-([0-9]+))?$"));
static QUALIFIED_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?i-u:b)([0-9]+)\.(?i-u:b)([0-9]+)"));
static INDEXED_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?i-u:bit)\[([0-9]+)"));
static LOCAL_BIT: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"^(?i-u:b)([0-9]+)"));

fn parse_byte_range(range: &str) -> Result<ByteRange, WireglyphError> {
    let m = BYTE_RANGE
        .captures(range)
        .ok_or_else(|| WireglyphError::plain(format!("Invalid byte range \"{range}\"")))?;
    let start = js::parse_int(&m[1]);
    let end = m.get(2).map_or(start, |g| js::parse_int(g.as_str()));
    Ok(ByteRange { start, end })
}

fn to_preset_name(name: &str) -> PresetName {
    match name {
        "accent" => PresetName::Accent,
        "muted" => PresetName::Muted,
        "fixed" => PresetName::Fixed,
        "note" => PresetName::Note,
        "warn" => PresetName::Warn,
        "error" => PresetName::Error,
        "blank" => PresetName::Blank,
        _ => PresetName::Data,
    }
}

fn to_connector_kind(kind: Option<&str>) -> ConnectorKind {
    match kind {
        Some("dotted") => ConnectorKind::Dotted,
        Some("dashed") => ConnectorKind::Dashed,
        Some("none") => ConnectorKind::None,
        _ => ConnectorKind::Solid,
    }
}

fn to_bits_view(kind: DetailKind) -> BitsView {
    match kind {
        DetailKind::Detail => BitsView::Detail,
        DetailKind::Stack => BitsView::Stack,
        DetailKind::Grid => BitsView::Grid,
    }
}

/// The `(byte, bit)` sort key of a bit label: `B15.b7`, `bit[3-1]`, `b2`.
fn bit_sort_key(range: &str) -> Option<(f64, f64)> {
    if let Some(m) = QUALIFIED_BIT.captures(range) {
        return Some((js::parse_int(&m[1]), js::parse_int(&m[2])));
    }
    if let Some(m) = INDEXED_BIT.captures(range) {
        return Some((0.0, js::parse_int(&m[1])));
    }
    LOCAL_BIT
        .captures(range)
        .map(|m| (0.0, js::parse_int(&m[1])))
}

/// Orders the bits by `bitOrder` (`lsb0`: ascending, anything else:
/// descending) when every label has a sort key and all are qualified or all
/// are local; otherwise keeps the written order.
fn order_bits(bits: Vec<NormalizedPacketBit>, bit_order: Option<&str>) -> Vec<NormalizedPacketBit> {
    let Some(bit_order) = bit_order.filter(|o| !o.is_empty()) else {
        return bits;
    };
    let keys: Option<Vec<(f64, f64)>> = bits.iter().map(|bit| bit_sort_key(&bit.range)).collect();
    let Some(keys) = keys else {
        return bits;
    };
    let domains: BTreeSet<bool> = keys.iter().map(|(byte, _)| *byte > 0.0).collect();
    if domains.len() > 1 {
        return bits;
    }
    let sign = if bit_order == "lsb0" { 1.0 } else { -1.0 };
    let mut keyed: Vec<_> = keys.into_iter().zip(bits).collect();
    keyed.sort_by(|(left, _), (right, _)| {
        let difference = if left.0 == right.0 {
            sign * (left.1 - right.1)
        } else {
            sign * (left.0 - right.0)
        };
        difference.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
    });
    keyed.into_iter().map(|(_, bit)| bit).collect()
}

fn adapt_bit(bit: &NormalizedBit) -> NormalizedPacketBit {
    NormalizedPacketBit {
        range: bit.bit_label.clone(),
        label: bit.label.clone(),
        value: bit.value.clone(),
        width_label: bit
            .width
            .filter(|w| *w > 1.0)
            .map(|w| format!("{}bit", js_number(w))),
        preset: to_preset_name(&bit.preset_name),
        role: bit.role.clone(),
    }
}

/// `adaptToNormalizedPacketDiagram`. Fails (as the original throws) on a field
/// range or detail range that is not `B<n>[-<m>]`: a `detailRange:` line
/// without a value on a field that has bits.
pub fn adapt_to_normalized_packet_diagram(
    normalized: &NormalizedPacket<'_>,
) -> Result<NormalizedPacketDiagram, WireglyphError> {
    let ast: &PacketDslAst = normalized.ast;

    // Later groups and details win, as with a JavaScript `Map`.
    let mut connectors: HashMap<&str, ConnectorKind> = HashMap::new();
    let mut details: HashMap<&str, (&str, DetailKind, &[NormalizedBit])> = HashMap::new();
    for group in &normalized.line_groups {
        if let Some(connector) = &group.connector {
            let kind = match connector.kind {
                ConnectorStyle::Solid => ConnectorKind::Solid,
                ConnectorStyle::Dotted => ConnectorKind::Dotted,
                ConnectorStyle::Dashed => ConnectorKind::Dashed,
            };
            connectors.insert(&connector.source_range, kind);
        }
        for detail in &group.details {
            details.insert(
                &detail.source_range,
                (&detail.detail_range, detail.kind, &detail.bits),
            );
        }
    }

    let mut fields = Vec::with_capacity(ast.fields.len());
    for field in &ast.fields {
        let range = parse_byte_range(&field.range)?;
        let detail = match details.get(field.range.as_str()) {
            Some((detail_range, kind, bits)) => {
                let connector = connectors
                    .get(field.range.as_str())
                    .copied()
                    .unwrap_or_else(|| to_connector_kind(field.connector.as_deref()));
                Some(NormalizedPacketDetail {
                    bits_view: to_bits_view(*kind),
                    detail_range: parse_byte_range(detail_range)?,
                    connector,
                    bits: order_bits(
                        bits.iter().map(adapt_bit).collect(),
                        field.bit_order.as_deref(),
                    ),
                    bits_columns: field.bits_columns,
                    bit_order: field.bit_order.clone(),
                })
            }
            None => None,
        };
        fields.push(NormalizedPacketField {
            range,
            label: field.label.clone(),
            value: field.value.clone(),
            size_label: field.size_label.clone(),
            preset: to_preset_name(&field.preset),
            role: field.role.clone(),
            detail,
        });
    }

    Ok(NormalizedPacketDiagram {
        title: ast.title.clone(),
        meta: ast.meta.clone(),
        cols: ast.cols,
        wrap: ast.wrap,
        ruler: ast.ruler.clone(),
        numbering: (ast.numbering.as_deref() == Some("bit")).then(|| "bit".to_owned()),
        diagram_renderer: (ast.diagram_renderer.as_deref() == Some("svg-parity"))
            .then(|| "svg-parity".to_owned()),
        fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::packet::normalize_packet;
    use crate::parser::packet::parse_packet_dsl;

    fn adapt(source: &str) -> Result<NormalizedPacketDiagram, WireglyphError> {
        let mut parse = Vec::new();
        let ast = parse_packet_dsl(source, 0, 1, &mut parse);
        let mut diagnostics = Vec::new();
        let normalized = normalize_packet(&ast, &mut diagnostics);
        adapt_to_normalized_packet_diagram(&normalized)
    }

    const BITS: &str = "title: T\ncols: 2\nB1-2: F @note role=f\n  bitsView: grid\n  bits:\n    b0: zero @data role=z\n    b7: seven\n    b3-b1: mid @weird role=m";

    #[test]
    fn details_carry_view_connector_bits_and_width_labels() {
        let d = adapt(BITS).unwrap();
        assert_eq!(d.fields[0].preset, PresetName::Note);
        let detail = d.fields[0].detail.as_ref().unwrap();
        assert_eq!(detail.bits_view, BitsView::Grid);
        assert_eq!(detail.connector, ConnectorKind::Solid);
        assert_eq!(
            detail.detail_range,
            ByteRange {
                start: 1.0,
                end: 2.0
            }
        );
        let labels: Vec<_> = detail
            .bits
            .iter()
            .map(|b| (b.range.as_str(), b.width_label.as_deref(), b.preset))
            .collect();
        assert_eq!(
            labels,
            [
                ("b0", None, PresetName::Data),
                ("b7", None, PresetName::Data),
                ("b3-b1", Some("3bit"), PresetName::Data),
            ]
        );
    }

    #[test]
    fn bit_order_sorts_only_when_every_key_resolves() {
        let sorted = |order: &str| -> Vec<String> {
            let d = adapt(&format!("title: T\ncols: 2\nB1-2: F @note role=f\n  bitsView: grid\n  bitOrder: {order}\n  bits:\n    b0: zero @data role=z\n    b7: seven\n    b3-b1: mid @weird role=m")).unwrap();
            d.fields[0]
                .detail
                .as_ref()
                .unwrap()
                .bits
                .iter()
                .map(|b| b.range.clone())
                .collect()
        };
        assert_eq!(sorted("lsb0"), ["b0", "b3-b1", "b7"]);
        assert_eq!(sorted("msb0"), ["b7", "b3-b1", "b0"]);
        // Unknown names behave as msb0; an empty name keeps the order.
        assert_eq!(sorted("other"), ["b7", "b3-b1", "b0"]);
        assert_eq!(sorted(""), ["b0", "b7", "b3-b1"]);
        // A label without a key keeps the written order.
        let d = adapt("title: T\ncols: 1\nB1: F\n  bitOrder: lsb0\n  bits:\n    b1: a\n    free: b\n    b0: c").unwrap();
        let bits: Vec<_> = d.fields[0]
            .detail
            .as_ref()
            .unwrap()
            .bits
            .iter()
            .map(|b| b.range.as_str())
            .collect();
        assert_eq!(bits, ["b1", "free", "b0"]);
        // Qualified and local labels are not mixed.
        let d = adapt("title: T\ncols: 2\nB1-2: F\n  bitOrder: lsb0\n  bits:\n    B2.b1: a\n    b0: c\n    B1.b0: d").unwrap();
        let bits: Vec<_> = d.fields[0]
            .detail
            .as_ref()
            .unwrap()
            .bits
            .iter()
            .map(|b| b.range.as_str())
            .collect();
        assert_eq!(bits, ["B2.b1", "b0", "B1.b0"]);
        let d = adapt("title: T\ncols: 2\nB1-2: F\n  bitOrder: lsb0\n  bits:\n    B2.b1: a\n    B1.b0: d\n    B1.b5: e").unwrap();
        let bits: Vec<_> = d.fields[0]
            .detail
            .as_ref()
            .unwrap()
            .bits
            .iter()
            .map(|b| b.range.as_str())
            .collect();
        assert_eq!(bits, ["B1.b0", "B1.b5", "B2.b1"]);
    }

    #[test]
    fn connector_comes_from_the_group_or_the_field() {
        let source = "title: T\ncols: 2\nB1: A\n  connector: dashed\n  bits:\n    b0: x\nB2: B\n  connector: none\n  bits:\n    b0: y";
        let d = adapt(source).unwrap();
        // Both fields are in the single line group; the group's connector is the
        // last one that is not `none` (A's), B falls back to its own `none`.
        assert_eq!(
            d.fields[0].detail.as_ref().unwrap().connector,
            ConnectorKind::Dashed
        );
        assert_eq!(
            d.fields[1].detail.as_ref().unwrap().connector,
            ConnectorKind::None
        );
    }

    #[test]
    fn an_empty_detail_range_is_an_error() {
        let e = adapt("title: T\ncols: 1\nB1: A\n  detailRange:\n  bits:\n    b0: x").unwrap_err();
        assert_eq!(e.code, None);
        assert_eq!(e.message, "Invalid byte range \"\"");
    }

    #[test]
    fn header_fields_are_copied() {
        let d = adapt("title: T\nmeta: M\ncols: 1\nwrap: none\nruler: byte\ndiagramRenderer: svg-parity\nB1: A").unwrap();
        assert_eq!(d.meta.as_deref(), Some("M"));
        assert_eq!(d.ruler.as_deref(), Some("byte"));
        assert_eq!(d.diagram_renderer.as_deref(), Some("svg-parity"));
        assert!(d.numbering.is_none());
    }
}
