// Ported from sotola122/beautiful-mermaid src/xychart/types.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

//! Parsed and positioned XY charts (`xychart/types.ts`).

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XyAxis {
    pub title: Option<String>,
    pub categories: Option<Vec<String>>,
    pub range: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesType {
    Bar,
    Line,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XySeries {
    pub type_: SeriesType,
    pub data: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XyChart {
    pub title: Option<String>,
    pub horizontal: bool,
    pub x_axis: XyAxis,
    pub y_axis: XyAxis,
    pub series: Vec<XySeries>,
}

#[derive(Debug, Clone)]
pub struct LegendItem {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub type_: SeriesType,
    pub series_index: usize,
    pub color_index: usize,
}

#[derive(Debug, Clone)]
pub struct PositionedTitle {
    pub text: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct AxisTitle {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub rotate: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    Start,
    Middle,
    End,
}

impl TextAnchor {
    pub fn as_str(self) -> &'static str {
        match self {
            TextAnchor::Start => "start",
            TextAnchor::Middle => "middle",
            TextAnchor::End => "end",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AxisTick {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub tx: f64,
    pub ty: f64,
    pub label_x: f64,
    pub label_y: f64,
    pub text_anchor: TextAnchor,
}

#[derive(Debug, Clone)]
pub struct PositionedAxis {
    pub title: Option<AxisTitle>,
    pub ticks: Vec<AxisTick>,
    /// `x1, y1, x2, y2`.
    pub line: (f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy)]
pub struct PlotArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedBar {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub value: f64,
    pub label: Option<String>,
    pub series_index: usize,
    pub color_index: usize,
}

#[derive(Debug, Clone)]
pub struct LinePoint {
    pub x: f64,
    pub y: f64,
    pub value: f64,
    pub label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PositionedLine {
    pub points: Vec<LinePoint>,
    pub series_index: usize,
    pub color_index: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct GridLine {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedXyChart {
    pub width: f64,
    pub height: f64,
    pub horizontal: bool,
    pub title: Option<PositionedTitle>,
    pub x_axis: PositionedAxis,
    pub y_axis: PositionedAxis,
    pub plot_area: PlotArea,
    pub bars: Vec<PositionedBar>,
    pub lines: Vec<PositionedLine>,
    pub grid_lines: Vec<GridLine>,
    pub legend: Vec<LegendItem>,
}
