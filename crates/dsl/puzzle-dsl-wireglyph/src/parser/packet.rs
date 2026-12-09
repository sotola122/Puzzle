// Ported from Wireglyph (not publicly available) src/parser/packet.ts (MIT, Copyright (c) sotola122)
//
//! The packet DSL: fence extraction and the text-to-AST parser.
//!
//! ```text
//! title: TCP header
//! cols: 20
//! B1-2: Src Port = 443 @accent role=port
//!   bitsView: grid
//!   bits:
//!     b7: URG
//! ```

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::fences::extract_blocks;
use crate::ast::{
    PacketBitAst, PacketDslAst, PacketDslDiagnostic, PacketFieldAst, SourcePosition, Wrap,
};
use crate::codes;
use crate::js;

/// ``^```packet[ \t]*$``: not ```` ```packet-table ````.
static PACKET_FENCE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"(?mR)^```packet[ \t]*$"));

/// Known top-level keys (order-independent).
const TOP_LEVEL_KEYS: [&str; 7] = [
    "title",
    "meta",
    "cols",
    "wrap",
    "ruler",
    "presets",
    "diagramRenderer",
];

/// `PacketBlock`: one ```` ```packet ```` fence of a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketBlock {
    pub block_index: u32,
    /// 1-based line of the opening fence.
    pub line_start: u32,
    /// 1-based line of the closing fence.
    pub line_end: u32,
    /// The opening fence line and the content up to the closing fence.
    pub raw_fence: String,
    /// The content between the fences, trimmed.
    pub dsl_text: String,
}

/// `PacketParseResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct PacketParseResult {
    pub blocks: Vec<PacketBlock>,
    pub asts: Vec<PacketDslAst>,
    pub diagnostics: Vec<PacketDslDiagnostic>,
}

/// `extractPacketBlocks`.
pub fn extract_packet_blocks(markdown: &str) -> Vec<PacketBlock> {
    extract_blocks(markdown, &PACKET_FENCE)
        .into_iter()
        .enumerate()
        .map(|(index, block)| PacketBlock {
            block_index: index as u32,
            line_start: block.line_start,
            line_end: block.line_end,
            raw_fence: block.raw_fence.to_owned(),
            dsl_text: block.dsl_text.to_owned(),
        })
        .collect()
}

/// `parsePacketBlocks`: extract, then parse every block.
pub fn parse_packet_blocks(markdown: &str) -> PacketParseResult {
    let blocks = extract_packet_blocks(markdown);
    let mut asts = Vec::with_capacity(blocks.len());
    let mut diagnostics = Vec::new();
    for block in &blocks {
        asts.push(parse_packet_dsl(
            &block.dsl_text,
            block.block_index,
            block.line_start + 1,
            &mut diagnostics,
        ));
    }
    PacketParseResult {
        blocks,
        asts,
        diagnostics,
    }
}

fn is_comment_or_blank(trimmed: &str) -> bool {
    trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#')
}

fn position(line: u32, block_index: u32) -> SourcePosition {
    SourcePosition {
        line,
        column: 0,
        block_index,
    }
}

/// `parsePacketDsl`: DSL text to AST. `line_offset` is the 1-based line of the
/// first line of `dsl_text`. Unknown field child keys are reported in
/// `diagnostics` (`PKT_E313`); everything else is the validator's business.
pub fn parse_packet_dsl(
    dsl_text: &str,
    block_index: u32,
    line_offset: u32,
    diagnostics: &mut Vec<PacketDslDiagnostic>,
) -> PacketDslAst {
    let lines: Vec<&str> = dsl_text.split('\n').collect();
    let mut fields: Vec<PacketFieldAst> = Vec::new();

    // First pass: the top-level key lines.
    let mut is_top_level = vec![false; lines.len()];
    let mut top_level: HashMap<&str, String> = HashMap::new();
    for (i, raw) in lines.iter().enumerate() {
        let trimmed = js::trim(raw);
        if is_comment_or_blank(trimmed) {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = js::trim(&trimmed[..colon]);
        if let Some(known) = TOP_LEVEL_KEYS.iter().find(|k| **k == key) {
            top_level.insert(known, js::trim(&trimmed[colon + 1..]).to_owned());
            is_top_level[i] = true;
        }
    }

    // Second pass: a state machine over the remaining lines. Unindented lines
    // are fields, indented lines are children of the last field; after a
    // `bits:` child, indented lines are bit entries.
    let mut in_bits = false;
    for (i, raw) in lines.iter().enumerate() {
        if is_top_level[i] {
            continue;
        }
        let trimmed = js::trim(raw);
        if is_comment_or_blank(trimmed) {
            continue;
        }
        let line = line_offset + i as u32;
        let indent = raw.chars().take_while(|c| js::is_space(*c)).count();

        if indent < 2 {
            in_bits = false;
            fields.push(parse_field_line(trimmed, block_index, line));
            continue;
        }

        let Some(current) = fields.last_mut() else {
            continue;
        };
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = js::trim(&trimmed[..colon]);
        let value = js::trim(&trimmed[colon + 1..]);

        if in_bits {
            current
                .bits
                .get_or_insert_with(Vec::new)
                .push(parse_bit_entry(trimmed, block_index, line));
            continue;
        }
        if key == "bits" {
            in_bits = true;
            continue;
        }
        if !apply_field_child(current, key, value) {
            diagnostics.push(PacketDslDiagnostic::error(
                codes::PKT_E313,
                block_index,
                line,
                format!("Unknown field key: {key}"),
                None,
            ));
        }
    }

    let truthy = |key: &str| top_level.get(key).filter(|v| !v.is_empty());
    PacketDslAst {
        block_index,
        source_position: position(line_offset, block_index),
        title: top_level.get("title").cloned().unwrap_or_default(),
        meta: top_level.get("meta").cloned(),
        cols: truthy("cols").map_or(0.0, |v| js::number(v)),
        wrap: top_level.get("wrap").map(|v| {
            if v == "none" {
                Wrap::None
            } else {
                Wrap::Columns(js::number(v))
            }
        }),
        ruler: top_level.get("ruler").cloned(),
        numbering: None,
        diagram_renderer: top_level.get("diagramRenderer").cloned(),
        // `presets:` is accepted and ignored; definitions are deferred.
        presets: None,
        fields,
    }
}

/// The parts of `label [= value] [@preset] [role=role]`.
struct Entry {
    label: String,
    value: Option<String>,
    preset: String,
    role: String,
}

/// The text after the first colon of a field or bit line, split on ` @`
/// (preset and role), ` = ` (value) and `role=`.
fn parse_entry(rest: &str) -> Entry {
    let mut entry = Entry {
        label: String::new(),
        value: None,
        preset: String::new(),
        role: String::new(),
    };
    if rest.is_empty() {
        return entry;
    }
    let (label_value, preset_role) = match rest.find(" @") {
        Some(at) => (js::trim(&rest[..at]), Some(js::trim(&rest[at + 2..]))),
        None => (rest, None),
    };
    match label_value.find(" = ") {
        Some(eq) => {
            js::trim(&label_value[..eq]).clone_into(&mut entry.label);
            entry.value = Some(js::trim(&label_value[eq + 3..]).to_owned());
        }
        None => label_value.clone_into(&mut entry.label),
    }
    if let Some(preset_role) = preset_role {
        match preset_role.find("role=") {
            Some(at) => {
                js::trim(&preset_role[..at]).clone_into(&mut entry.preset);
                js::trim(&preset_role[at + 5..]).clone_into(&mut entry.role);
            }
            None => preset_role.clone_into(&mut entry.preset),
        }
    }
    entry
}

/// Splits `Range: rest` at the first colon.
fn split_range(trimmed: &str) -> (&str, &str) {
    match trimmed.find(':') {
        Some(colon) => (js::trim(&trimmed[..colon]), js::trim(&trimmed[colon + 1..])),
        None => (trimmed, ""),
    }
}

/// `Range: Label [= Value] [@Preset] [role=Role]`; ranges are `B1`, `B2-17`,
/// `Byte1`, `Byte2-17`.
fn parse_field_line(trimmed: &str, block_index: u32, line: u32) -> PacketFieldAst {
    let (range, rest) = split_range(trimmed);
    let entry = parse_entry(rest);
    PacketFieldAst {
        source_position: position(line, block_index),
        range: range.to_owned(),
        label: entry.label,
        value: entry.value,
        preset: entry.preset,
        role: entry.role,
        bits_view: None,
        detail_placement: None,
        detail_range: None,
        connector: None,
        size_label: None,
        bits_columns: None,
        bit_order: None,
        bits: None,
    }
}

/// `b7: Label @preset role=role`; bit ranges are `b7`, `b0`, `bit[15-1]`,
/// `bit[0]`, `B15.b7-B16.b1`.
fn parse_bit_entry(trimmed: &str, block_index: u32, line: u32) -> PacketBitAst {
    let (range, rest) = split_range(trimmed);
    let entry = parse_entry(rest);
    PacketBitAst {
        source_position: position(line, block_index),
        bit_range: range.to_owned(),
        label: entry.label,
        value: entry.value,
        preset: entry.preset,
        role: entry.role,
    }
}

/// Applies a recognised child key to the field; `false` for unknown keys.
fn apply_field_child(field: &mut PacketFieldAst, key: &str, value: &str) -> bool {
    match key {
        "bitsView" => field.bits_view = Some(value.to_owned()),
        "detailPlacement" => field.detail_placement = Some(value.to_owned()),
        "detailRange" => field.detail_range = Some(value.to_owned()),
        "connector" => field.connector = Some(value.to_owned()),
        "bitsColumns" => field.bits_columns = Some(js::number(value)),
        "bitOrder" => field.bit_order = Some(value.to_owned()),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> (PacketDslAst, Vec<PacketDslDiagnostic>) {
        let mut diagnostics = Vec::new();
        let ast = parse_packet_dsl(text, 0, 1, &mut diagnostics);
        (ast, diagnostics)
    }

    #[test]
    fn parses_top_level_keys_fields_and_bits() {
        let (ast, diagnostics) = parse(
            "title: Demo\nmeta: m\ncols: 4\nwrap: none\nruler: byte\ndiagramRenderer: svg-parity\n\
             // c\nB1: Flags = 0x5 @accent role=flags\n  bitsView: stack\n  detailRange: B1-2\n  \
             connector: dashed\n  bitsColumns: 2\n  bitOrder: lsb0\n  bits:\n    b7: URG = 1 @warn role=urg\n    b0: FIN\nB2-4: Rest",
        );
        assert!(diagnostics.is_empty());
        assert_eq!((ast.title.as_str(), ast.cols), ("Demo", 4.0));
        assert_eq!(ast.meta.as_deref(), Some("m"));
        assert_eq!(ast.wrap, Some(Wrap::None));
        assert_eq!(ast.ruler.as_deref(), Some("byte"));
        assert_eq!(ast.fields.len(), 2);
        let f = &ast.fields[0];
        assert_eq!(
            (f.range.as_str(), f.label.as_str(), f.value.as_deref()),
            ("B1", "Flags", Some("0x5"))
        );
        assert_eq!((f.preset.as_str(), f.role.as_str()), ("accent", "flags"));
        assert_eq!(f.bits_view.as_deref(), Some("stack"));
        assert_eq!(f.detail_range.as_deref(), Some("B1-2"));
        assert_eq!(f.connector.as_deref(), Some("dashed"));
        assert_eq!(f.bits_columns, Some(2.0));
        assert_eq!(f.bit_order.as_deref(), Some("lsb0"));
        let bits = f.bits.as_ref().unwrap();
        assert_eq!(bits.len(), 2);
        assert_eq!(bits[0].bit_range, "b7");
        assert_eq!(bits[0].value.as_deref(), Some("1"));
        assert_eq!(
            (bits[0].preset.as_str(), bits[0].role.as_str()),
            ("warn", "urg")
        );
        assert_eq!(
            (bits[1].label.as_str(), bits[1].preset.as_str()),
            ("FIN", "")
        );
        assert_eq!(f.source_position.line, 8);
        assert_eq!(bits[0].source_position.line, 15);
        assert_eq!(ast.fields[1].source_position.line, 17);
    }

    #[test]
    fn numbers_follow_javascript_number() {
        let (ast, _) = parse("cols: abc\nwrap: 0x10");
        assert!(ast.cols.is_nan());
        assert_eq!(ast.wrap, Some(Wrap::Columns(16.0)));
        let (ast, _) = parse("cols:\nwrap:");
        assert_eq!(ast.cols, 0.0);
        assert_eq!(ast.wrap, Some(Wrap::Columns(0.0)));
    }

    #[test]
    fn unknown_child_keys_are_reported_with_their_line() {
        let (_, diagnostics) = parse("title: T\nB1: A\n  colour: red\n  bitsView: grid");
        assert_eq!(diagnostics.len(), 1);
        let d = &diagnostics[0];
        assert_eq!((d.code, d.line), (codes::PKT_E313, 3));
        assert_eq!(d.message, "Unknown field key: colour");
        assert!(d.is_error());
    }

    #[test]
    fn indented_lines_before_any_field_and_without_colon_are_skipped() {
        let (ast, diagnostics) = parse("  orphan: 1\nB1: A\n  no colon here");
        assert!(diagnostics.is_empty());
        assert_eq!(ast.fields.len(), 1);
    }

    #[test]
    fn a_new_field_ends_bit_mode() {
        let (ast, diagnostics) = parse("B1: A\n  bits:\n    b0: x\nB2: B\n  bitsView: grid");
        assert!(diagnostics.is_empty());
        assert_eq!(ast.fields[0].bits.as_ref().unwrap().len(), 1);
        assert_eq!(ast.fields[1].bits_view.as_deref(), Some("grid"));
    }

    #[test]
    fn the_first_colon_and_first_markers_split_the_line() {
        let (ast, _) = parse("B1: a: b = c = d @x role=y role=z");
        let f = &ast.fields[0];
        assert_eq!(f.label, "a: b");
        assert_eq!(f.value.as_deref(), Some("c = d"));
        assert_eq!((f.preset.as_str(), f.role.as_str()), ("x", "y role=z"));
        let (ast, _) = parse("B1");
        assert_eq!(ast.fields[0].range, "B1");
        assert_eq!(ast.fields[0].label, "");
    }

    #[test]
    fn top_level_keys_may_be_indented_and_override_each_other() {
        let (ast, _) = parse("title: a\n  title: b\npresets: x");
        assert_eq!(ast.title, "b");
        assert!(ast.fields.is_empty());
    }

    #[test]
    fn blocks_are_extracted_and_parsed_with_document_lines() {
        let doc = "# T\n\n```packet\ntitle: A\ncols: 1\nB1: X\n```\n\n```packet-table\nq\n```\n";
        let parsed = parse_packet_blocks(doc);
        assert_eq!(parsed.blocks.len(), 1);
        assert_eq!(
            (parsed.blocks[0].line_start, parsed.blocks[0].line_end),
            (3, 7)
        );
        assert_eq!(parsed.asts[0].source_position.line, 4);
        assert_eq!(parsed.asts[0].fields[0].source_position.line, 6);
    }
}
