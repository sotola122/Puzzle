// Ported from Wireglyph (not publicly available) src/model/packet-diagram.ts (MIT, Copyright (c) sotola122)
//
//! The normalised packet diagram the layout consumes.
//!
//! Serialises to the JSON of the `diagram.json` goldens.

use serde::Serialize;

use crate::ast::{ByteRange, Wrap};

/// `ConnectorKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectorKind {
    Solid,
    Dotted,
    Dashed,
    None,
}

/// `BitsView`. The adapter only produces `Detail`, `Stack` and `Grid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BitsView {
    Compact,
    Detail,
    Stack,
    Grid,
    None,
}

/// `PresetName`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetName {
    Accent,
    Data,
    Muted,
    Fixed,
    Note,
    Warn,
    Error,
    Blank,
}

impl PresetName {
    /// The text of the preset, as it appears in `data-bit-preset`.
    pub fn as_str(self) -> &'static str {
        match self {
            PresetName::Accent => "accent",
            PresetName::Data => "data",
            PresetName::Muted => "muted",
            PresetName::Fixed => "fixed",
            PresetName::Note => "note",
            PresetName::Warn => "warn",
            PresetName::Error => "error",
            PresetName::Blank => "blank",
        }
    }
}

/// `NormalizedPacketDiagram`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedPacketDiagram {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
    pub cols: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<Wrap>,
    /// `field`, `byte` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruler: Option<String>,
    /// `bit` for register maps (`7:0` ruler labels); absent for byte ranges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagram_renderer: Option<String>,
    pub fields: Vec<NormalizedPacketField>,
}

/// `NormalizedPacketField`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedPacketField {
    pub range: ByteRange,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Display size of register bits and memory regions; packets omit it and
    /// show `<n>B`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_label: Option<String>,
    pub preset: PresetName,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<NormalizedPacketDetail>,
}

/// `NormalizedPacketDetail`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedPacketDetail {
    pub bits_view: BitsView,
    pub detail_range: ByteRange,
    pub connector: ConnectorKind,
    pub bits: Vec<NormalizedPacketBit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits_columns: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bit_order: Option<String>,
}

/// `NormalizedPacketBit`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedPacketBit {
    pub range: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_label: Option<String>,
    pub preset: PresetName,
    pub role: String,
}

/// A point of the layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// An axis-aligned box of the layout (`Box` in the original).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One text line group of a detail panel row.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailRowLayout {
    pub row_height: f64,
    pub primary_baseline_offset: f64,
    pub secondary_baseline_offset: Option<f64>,
    pub value_baseline_offset: Option<f64>,
    pub range_lines: Vec<String>,
    pub label_lines: Vec<String>,
    pub value_lines: Vec<String>,
    pub width_lines: Vec<String>,
}

/// The measured size of a detail panel.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailPanelMeasure {
    pub width: f64,
    pub height: f64,
    pub header_height: f64,
    pub body_offset_y: f64,
    pub body_height: f64,
    pub title_baseline_offset: f64,
    pub badge_height: f64,
    pub badge_y_offset: f64,
    pub rows: usize,
    pub row_height: f64,
    pub row_heights: Vec<f64>,
    pub primary_baseline_offset: f64,
    pub secondary_baseline_offset: Option<f64>,
    pub value_baseline_offset: Option<f64>,
    pub bits_columns: usize,
    pub title_lines: Vec<String>,
    pub badge_label: String,
    pub header_stacked: bool,
    pub row_layouts: Vec<DetailRowLayout>,
}
