// Ported from Wireglyph (not publicly available) src/ast/packet.ts (MIT, Copyright (c) sotola122)
//
//! The packet DSL syntax tree and its diagnostics.
//!
//! The tree serialises to the same JSON as the TypeScript objects
//! (`JSON.stringify`: camelCase keys, absent optionals omitted, `NaN` as
//! `null`), which is what the `ast.json` goldens record. Numbers are `f64`
//! because the originals are JavaScript numbers: `cols: abc` parses to `NaN`
//! and is rejected later by the validator, not by the parser.
//!
//! The layout types of the original file (`PacketDiagramLayout`, `SvgFragment`
//! and the like) are never constructed anywhere in Wireglyph and are not
//! ported. The rendering stages use their own layout structs.

use std::collections::BTreeMap;

use puzzle_diag::Severity;
use serde::{Serialize, Serializer};

/// 1-based line, 0-based column, 0-based block index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePosition {
    pub line: u32,
    pub column: u32,
    pub block_index: u32,
}

/// `wrap: number | "none"`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wrap {
    None,
    Columns(f64),
}

impl Serialize for Wrap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Wrap::None => serializer.serialize_str("none"),
            Wrap::Columns(n) => serializer.serialize_f64(*n),
        }
    }
}

/// A named preset (`fill`, `stroke`, `text`). The parser never produces
/// presets; the field exists because the validator and normaliser handle it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PacketPreset {
    pub fill: String,
    pub stroke: String,
    pub text: String,
}

/// Root node of one packet (or register map, or memory map) description.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketDslAst {
    pub block_index: u32,
    pub source_position: SourcePosition,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
    pub cols: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<Wrap>,
    /// `field`, `byte` or `none` once validated; any text before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruler: Option<String>,
    /// `bit` for register maps (`7:0` ruler labels); absent for byte ranges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagram_renderer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presets: Option<BTreeMap<String, PacketPreset>>,
    pub fields: Vec<PacketFieldAst>,
}

/// One field line with its indented children.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketFieldAst {
    pub source_position: SourcePosition,
    /// `B1`, `B2-17`, `Byte3`: as written.
    pub range: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub preset: String,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits_view: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_placement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_range: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector: Option<String>,
    /// Display size override of register and memory maps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits_columns: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bit_order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits: Option<Vec<PacketBitAst>>,
}

/// One entry under `bits:`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketBitAst {
    pub source_position: SourcePosition,
    /// `b7`, `bit[15-1]`, `B15.b7-B16.b1`: as written.
    pub bit_range: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub preset: String,
    pub role: String,
}

/// A resolved, 1-based, inclusive byte range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ByteRange {
    pub start: f64,
    pub end: f64,
}

/// A finding of the parser, validator or normaliser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketDslDiagnostic {
    /// `PKT_E3xx` or `PKT_W2xx`, see [`crate::codes`].
    pub code: &'static str,
    pub severity: Severity,
    pub block_index: u32,
    /// 1-based line inside the description.
    pub line: u32,
    pub message: String,
    pub source_excerpt: Option<String>,
}

impl PacketDslDiagnostic {
    /// `makeError`.
    pub fn error(
        code: &'static str,
        block_index: u32,
        line: u32,
        message: impl Into<String>,
        source_excerpt: Option<String>,
    ) -> Self {
        Self {
            code,
            severity: Severity::Error,
            block_index,
            line,
            message: message.into(),
            source_excerpt,
        }
    }

    /// `makeWarning`.
    pub fn warning(
        code: &'static str,
        block_index: u32,
        line: u32,
        message: impl Into<String>,
        source_excerpt: Option<String>,
    ) -> Self {
        Self {
            code,
            severity: Severity::Warning,
            block_index,
            line,
            message: message.into(),
            source_excerpt,
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// `[packet:PKT_E301] block=2 line=17: Invalid renderer "html-grid"`, with
    /// the source excerpt on a second line. `formatDiagnostic`.
    pub fn format(&self) -> String {
        let mut text = format!(
            "[packet:{}] block={} line={}: {}",
            self.code, self.block_index, self.line, self.message
        );
        if let Some(excerpt) = self.source_excerpt.as_deref().filter(|e| !e.is_empty()) {
            text.push_str("\n  | ");
            text.push_str(excerpt);
        }
        text
    }
}
