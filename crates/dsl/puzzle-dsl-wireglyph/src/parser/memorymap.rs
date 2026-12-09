// Ported from Wireglyph (not publicly available) src/parser/memorymap.ts (MIT, Copyright (c) sotola122)
//
//! The memory map DSL.
//!
//! ```text
//! memorymap
//! title: RP2040 address map
//! cols: 16
//! [0x00000000-0x00003fff] ROM @fixed role=rom
//! 0x20000000-0x2003ffff: SRAM @accent role=ram
//! ```
//!
//! Regions are parsed into the packet AST as well (the column allocation is
//! proportional to the region size), but the renderer draws the regions
//! themselves: a vertical address axis.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::ast::{PacketDslAst, PacketFieldAst, SourcePosition, Wrap};
use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::js::{self, SPACE_CLASS};
use puzzle_dsl_core::{js_number, js_round};

fn address_pattern() -> &'static str {
    "0x[0-9a-fA-F]+|[0-9]+"
}

static BRACKET_RE: LazyLock<Regex> = LazyLock::new(|| {
    let (s, a) = (SPACE_CLASS, address_pattern());
    puzzle_dsl_core::static_regex(&format!(
        r"^\[({a})[{s}]*-[{s}]*({a})\][{s}]+([^@]+?)(?:[{s}]+@([^{s}]+))?(?:[{s}]+role=([^{s}]+))?[{s}]*$"
    ))
});

static COLON_RE: LazyLock<Regex> = LazyLock::new(|| {
    let (s, a) = (SPACE_CLASS, address_pattern());
    puzzle_dsl_core::static_regex(&format!(
        r"^({a})[{s}]*-[{s}]*({a})[{s}]*:[{s}]*([^@]+?)(?:[{s}]+@([^{s}]+))?(?:[{s}]+role=([^{s}]+))?[{s}]*$"
    ))
});

static KIND_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    puzzle_dsl_core::static_regex(&format!(
        r"^[{SPACE_CLASS}]*(?i-u:memory[-_]?map)[ \t]*\r?\n"
    ))
});

/// `MemoryMapRegion`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemoryMapRegion {
    pub start: f64,
    pub end: f64,
    pub label: String,
    pub preset: String,
    pub role: String,
}

/// `MemoryMapParseResult`; serialises as the golden's `{ast, regions}`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemoryMapParseResult {
    pub ast: PacketDslAst,
    pub regions: Vec<MemoryMapRegion>,
    /// Whether the source has a `title:` line (the AST title defaults to `Memory Map`).
    #[serde(skip)]
    pub has_title: bool,
}

fn position(block_index: u32, line: u32) -> SourcePosition {
    SourcePosition {
        line,
        column: 0,
        block_index,
    }
}

fn parse_addr(value: &str) -> f64 {
    if value.starts_with("0x") || value.starts_with("0X") {
        js::parse_hex(value)
    } else {
        js::parse_int(value)
    }
}

/// `1 MiB`, `16 KiB` or `100 B`: the size of `start..=end`. `formatAddressSpan`.
pub fn format_address_span(start: f64, end: f64) -> String {
    let bytes = end - start + 1.0;
    let mib = 1024.0 * 1024.0;
    let kib = 1024.0;
    if bytes >= mib && bytes % mib == 0.0 {
        return format!("{} MiB", js_number(bytes / mib));
    }
    if bytes >= kib && bytes % kib == 0.0 {
        return format!("{} KiB", js_number(bytes / kib));
    }
    format!("{} B", js_number(bytes))
}

/// Removes a leading `memorymap` / `memory-map` / `memory_map` line (and the
/// blank lines before it). `stripKindHeader`.
pub fn strip_kind_header(source: &str) -> &str {
    match KIND_HEADER.find(source) {
        Some(header) => &source[header.end()..],
        None => source,
    }
}

/// The number of lines [`strip_kind_header`] removes.
pub fn kind_header_lines(source: &str) -> u32 {
    KIND_HEADER
        .find(source)
        .map_or(0, |header| header.as_str().matches('\n').count() as u32)
}

/// Splits `cols` columns over the regions in proportion to their sizes, at
/// least one each, and fixes the rounding error one column at a time.
/// Returns 1-based inclusive column spans.
fn allocate_columns(regions: &[MemoryMapRegion], cols: f64) -> Vec<(f64, f64)> {
    let sizes: Vec<f64> = regions.iter().map(|r| r.end - r.start + 1.0).collect();
    let total = sizes.iter().fold(0.0, |sum, size| sum + size);
    let mut raw: Vec<f64> = sizes
        .iter()
        .map(|size| js_round(size / total * cols).max(1.0))
        .collect();
    let mut diff = cols - raw.iter().fold(0.0, |sum, size| sum + size);
    let mut index = 0usize;
    while diff != 0.0 && !raw.is_empty() {
        let next = index % raw.len();
        if diff > 0.0 {
            raw[next] += 1.0;
            diff -= 1.0;
        } else if raw[next] > 1.0 {
            raw[next] -= 1.0;
            diff += 1.0;
        }
        index += 1;
        if index as f64 > cols * 4.0 {
            break;
        }
    }
    let mut cursor = 1.0;
    raw.iter()
        .map(|width| {
            let span = (cursor, cursor + width - 1.0);
            cursor += width;
            span
        })
        .collect()
}

/// `parseMemoryMapDSL`. `line_offset` is the 1-based line of the first line of
/// the text after the kind header.
pub fn parse_memory_map_dsl(
    source: &str,
    block_index: u32,
    line_offset: u32,
) -> Result<MemoryMapParseResult, WireglyphError> {
    let text = strip_kind_header(source).replace("\r\n", "\n");
    let mut title = "Memory Map".to_owned();
    let mut has_title = false;
    let mut meta: Option<String> = None;
    let mut cols = 16.0;
    let mut regions: Vec<MemoryMapRegion> = Vec::new();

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
        if let Some(rest) = js::after_key(trimmed, "cols") {
            cols = js::number(rest);
            continue;
        }
        let Some(m) = BRACKET_RE
            .captures(trimmed)
            .or_else(|| COLON_RE.captures(trimmed))
        else {
            return Err(WireglyphError::coded(
                codes::WG_E_MEMORY_REGION,
                format!("invalid region line: {trimmed}"),
                Some(line),
            ));
        };
        let start = parse_addr(&m[1]);
        let end = parse_addr(&m[2]);
        if !start.is_finite() || !end.is_finite() || end < start {
            return Err(WireglyphError::coded(
                codes::WG_E_MEMORY_RANGE,
                format!("invalid address range {}-{}", &m[1], &m[2]),
                Some(line),
            ));
        }
        regions.push(MemoryMapRegion {
            start,
            end,
            label: js::trim(&m[3]).to_owned(),
            preset: m.get(4).map_or("data", |g| g.as_str()).to_owned(),
            role: m.get(5).map_or("region", |g| g.as_str()).to_owned(),
        });
    }

    if !(cols.is_finite() && cols.fract() == 0.0) || cols <= 0.0 {
        return Err(WireglyphError::coded(
            codes::WG_E_MEMORY_COLS,
            "invalid cols",
            None,
        ));
    }
    if regions.is_empty() {
        return Err(WireglyphError::coded(
            codes::WG_E_MEMORY_EMPTY,
            "no regions",
            None,
        ));
    }

    let spans = allocate_columns(&regions, cols);
    let fields = regions
        .iter()
        .zip(&spans)
        .map(|(region, &(first, last))| PacketFieldAst {
            source_position: position(block_index, line_offset),
            range: if first == last {
                format!("B{}", js_number(first))
            } else {
                format!("B{}-{}", js_number(first), js_number(last))
            },
            label: region.label.clone(),
            value: Some(format!(
                "0x{}-0x{}",
                js::to_hex(region.start),
                js::to_hex(region.end)
            )),
            preset: region.preset.clone(),
            role: region.role.clone(),
            bits_view: None,
            detail_placement: None,
            detail_range: None,
            connector: None,
            size_label: Some(format_address_span(region.start, region.end)),
            bits_columns: None,
            bit_order: None,
            bits: None,
        })
        .collect();

    let ast = PacketDslAst {
        block_index,
        source_position: position(block_index, line_offset),
        title,
        meta: meta.filter(|m| !m.is_empty()),
        cols,
        wrap: Some(Wrap::None),
        ruler: Some("field".to_owned()),
        numbering: None,
        diagram_renderer: Some("svg-parity".to_owned()),
        presets: None,
        fields,
    };
    Ok(MemoryMapParseResult {
        ast,
        regions,
        has_title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<MemoryMapParseResult, WireglyphError> {
        parse_memory_map_dsl(source, 0, 1)
    }

    #[test]
    fn address_spans_use_the_largest_exact_unit() {
        assert_eq!(format_address_span(0.0, f64::from(0x3fff)), "16 KiB");
        assert_eq!(format_address_span(0.0, f64::from(0x1f_ffff)), "2 MiB");
        assert_eq!(format_address_span(0.0, f64::from(0x4ff)), "1280 B");
        assert_eq!(
            format_address_span(0.0, 1535.0),
            "1.5 KiB".replace("1.5 KiB", "1536 B")
        );
        assert_eq!(format_address_span(16.0, 16.0), "1 B");
    }

    #[test]
    fn both_region_syntaxes_parse_and_columns_follow_sizes() {
        let r = parse(
            "memorymap\ntitle: Map\nmeta: m\ncols: 8\n[0x0-0x3fff] ROM @fixed role=rom\n0x2000_0000 - x\n0x20000000-0x2003ffff : RAM @accent role=ram",
        );
        assert!(r.is_err());
        let r = parse(
            "memorymap\ntitle: Map\nmeta: m\ncols: 8\n[0x0-0x3fff] ROM @fixed role=rom\n0x20000000-0x2003ffff : RAM @accent role=ram\n[ 1 - 2 ] tiny",
        );
        // The third line is not a region ("[ 1" has a space after the bracket).
        assert_eq!(r.unwrap_err().code, Some(codes::WG_E_MEMORY_REGION));
        let r = parse(
            "memorymap\ntitle: Map\nmeta: m\ncols: 8\n[0x0-0x3fff] ROM @fixed role=rom\n0x20000000-0x2003ffff : RAM @accent role=ram\n[0x30000000-0x30000000] tiny",
        )
        .unwrap();
        assert_eq!(r.regions.len(), 3);
        let spans: Vec<_> = r.ast.fields.iter().map(|f| f.range.as_str()).collect();
        assert_eq!(spans.iter().filter(|s| s.starts_with('B')).count(), 3);
        // Columns add up to `cols` and every region keeps at least one.
        assert_eq!(spans.first(), Some(&"B1"));
        assert_eq!(spans.last().map(|s| s.ends_with('8')), Some(true));
        assert_eq!(r.ast.fields[0].value.as_deref(), Some("0x0-0x3fff"));
        assert_eq!(r.ast.fields[0].size_label.as_deref(), Some("16 KiB"));
        assert_eq!(r.ast.fields[1].role, "ram");
        assert_eq!(r.ast.fields[2].preset, "data");
        assert_eq!(r.ast.fields[2].role, "region");
        assert_eq!(r.ast.meta.as_deref(), Some("m"));
        assert!(r.has_title);
    }

    #[test]
    fn decimal_addresses_and_defaults() {
        let r = parse("[0-1023] Low\n[1024 - 2047] High").unwrap();
        assert_eq!(r.ast.title, "Memory Map");
        assert!(!r.has_title);
        assert_eq!(r.ast.cols, 16.0);
        assert_eq!(r.ast.fields[0].size_label.as_deref(), Some("1 KiB"));
        assert_eq!(r.ast.fields[0].range, "B1-8");
        assert_eq!(r.ast.fields[1].range, "B9-16");
        assert!(r.ast.meta.is_none());
    }

    #[test]
    fn errors_carry_code_message_and_line() {
        let cases = [
            ("title: x", codes::WG_E_MEMORY_EMPTY, "no regions", None),
            (
                "cols: 0\n[0-1] a",
                codes::WG_E_MEMORY_COLS,
                "invalid cols",
                None,
            ),
            (
                "cols: 4.5\n[0-1] a",
                codes::WG_E_MEMORY_COLS,
                "invalid cols",
                None,
            ),
            (
                "[0-1] a\nfoo",
                codes::WG_E_MEMORY_REGION,
                "invalid region line: foo",
                Some(2),
            ),
            (
                "[0x10-0x0f] a",
                codes::WG_E_MEMORY_RANGE,
                "invalid address range 0x10-0x0f",
                Some(1),
            ),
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
    fn rounding_error_is_spread_one_column_at_a_time() {
        // 3 equal regions over 16 columns: 5, 5, 5 rounds to 15, one column is added in order.
        let r = parse("[0-9] a\n[10-19] b\n[20-29] c").unwrap();
        let spans: Vec<_> = r.ast.fields.iter().map(|f| f.range.as_str()).collect();
        assert_eq!(spans, ["B1-6", "B7-11", "B12-16"]);
        // More regions than columns: each keeps one column, the sum may exceed `cols`.
        let r = parse("cols: 2\n[0-0] a\n[1-1] b\n[2-2] c").unwrap();
        let spans: Vec<_> = r.ast.fields.iter().map(|f| f.range.as_str()).collect();
        assert_eq!(spans, ["B1", "B2", "B3"]);
    }

    #[test]
    fn kind_header_shifts_line_numbers() {
        let source = "memory-map\r\n[0-1] a\nbad";
        assert_eq!(kind_header_lines(source), 1);
        let e = parse_memory_map_dsl(source, 0, 1 + kind_header_lines(source)).unwrap_err();
        assert_eq!(e.line, Some(3));
        assert_eq!(strip_kind_header("Memory_Map\nx"), "x");
        assert_eq!(strip_kind_header("memorymapx\nx"), "memorymapx\nx");
    }
}
