// Ported from Wireglyph (not publicly available) src/layout/packet.ts (MIT, Copyright (c) sotola122)
//
//! Layout of packet pages: line groups of a ruler and a field row, callouts
//! for labels that do not fit their cell, detail panels in lanes below the
//! field row, connectors from fields to panels, and pagination.
//!
//! All coordinates are `f64` user units of the 1200-unit-wide drawing, computed
//! in the order of the original so that the numbers agree to the last digit.

use crate::ast::{ByteRange, Wrap};
use crate::diagnostics::WireglyphError;
use crate::js;
use crate::layout::measure::{
    DetailPanelMeasureInput, compute_auto_detail_range, effective_columns, measure_detail_panel,
    min_detail_columns, natural_detail_width,
};
use crate::layout::text::{
    fit_then_wrap, measure_text_width, packet_text_block_height, text_box_width, wrap_packet_text,
};
use crate::layout::theme::{RenderOptions, ResolvedPacketTheme, resolve_packet_theme};
use crate::layout::tokens::{
    self as t, FontSizes, LINE_GROUP_GAP, MARGIN_X, PACKET_PRINT_FONT_SCALE, PACKET_PT_PER_MM,
    TEXT_DESCENT, WIDTH, column_width, field_text, page_header, usable_width,
};
use crate::model::{
    BitsView, ConnectorKind, DetailPanelMeasure, NormalizedPacketDiagram, NormalizedPacketField,
    Point, Rect,
};
use puzzle_dsl_core::{PacketColors, PacketWidth, js_number, round_to_fixed};

/// `FieldTextLayout`: the wrapped texts of a field cell and the cell height
/// they need.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldTextLayout {
    pub height: f64,
    pub label_baseline_offset: f64,
    pub label_line_height: f64,
    pub label_font_size: f64,
    pub label_lines: Vec<String>,
    /// The label moved to a callout under the row.
    pub external_label: bool,
    /// `None` when the cell is too narrow for its own size caption.
    pub size_baseline_offset: Option<f64>,
    pub value_baseline_offset: Option<f64>,
    pub value_font_size: f64,
    pub value_lines: Vec<String>,
}

/// `PageHeaderLayout`: the title and description bands.
#[derive(Debug, Clone, PartialEq)]
pub struct PageHeaderLayout {
    pub title_box: Rect,
    pub title_baseline_y: f64,
    pub title_lines: Vec<String>,
    pub meta_box: Rect,
    pub meta_baseline_y: f64,
    pub meta_lines: Vec<String>,
    pub body_start_y: f64,
}

/// `PlacedFieldLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFieldLayout {
    /// Index into [`NormalizedPacketDiagram::fields`].
    pub field: usize,
    pub bounds: Rect,
    pub source_range: ByteRange,
    pub text: FieldTextLayout,
}

/// `ConnectorLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorLayout {
    pub points: Vec<Point>,
    /// Never [`ConnectorKind::None`].
    pub kind: ConnectorKind,
}

/// `DetailPanelPlacement`.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailPanelPlacement {
    pub field: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub measure: DetailPanelMeasure,
}

/// `FieldCalloutLayout`: the full name of a cell too narrow to hold it, under
/// the field row with a leader back to the cell.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldCalloutLayout {
    pub field: usize,
    pub text: String,
    pub font_size: f64,
    /// Text centre x.
    pub x: f64,
    pub baseline_y: f64,
    /// From the cell's bottom edge to the text top.
    pub leader: Vec<Point>,
}

/// How the ruler above a line group is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerMode {
    /// One label per field.
    Field,
    /// One label per byte.
    Byte,
    None,
    /// An unvalidated ruler name: draws the grid lines but no labels, as the original does.
    Other,
}

impl RulerMode {
    fn of(ruler: Option<&str>) -> Self {
        match ruler {
            None | Some("field") => RulerMode::Field,
            Some("byte") => RulerMode::Byte,
            Some("none") => RulerMode::None,
            Some(_) => RulerMode::Other,
        }
    }
}

/// `LineGroupLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct LineGroupLayout {
    pub include_field: bool,
    pub ruler_mode: RulerMode,
    pub line_start: f64,
    pub line_end: f64,
    pub y: f64,
    pub field_y: f64,
    pub fields: Vec<PlacedFieldLayout>,
    pub connectors: Vec<ConnectorLayout>,
    pub panels: Vec<DetailPanelPlacement>,
    pub callouts: Vec<FieldCalloutLayout>,
    pub height: f64,
    pub lane_count: usize,
}

/// `PacketPageLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct PacketPageLayout {
    /// `None` when the bands are not drawn.
    pub header: Option<PageHeaderLayout>,
    pub slices: Vec<LineGroupLayout>,
    pub height: f64,
    /// 1-based.
    pub page_index: usize,
    pub byte_ranges: Vec<ByteRange>,
    pub width_mode: PacketWidth,
    pub standalone: bool,
    pub id_prefix: String,
    pub content_width_mm: f64,
    pub fonts: FontSizes,
    pub font_family: String,
    pub colors: PacketColors,
}

/// A slice of the detail lanes of a line group (`laneSlice`).
#[derive(Debug, Clone, Copy)]
pub struct LaneSlice {
    pub start: usize,
    pub count: usize,
    pub include_field: bool,
}

const BOTTOM_PADDING: f64 = 20.0;

/// `packetPageContentBudgetHeight`: the room for line groups on a page.
pub fn packet_page_content_budget_height(
    header_body_start_y: f64,
    bottom_padding: f64,
    content_height_mm: f64,
) -> f64 {
    let total_height_uu = content_height_mm * PACKET_PT_PER_MM * PACKET_PRINT_FONT_SCALE;
    (total_height_uu - header_body_start_y - bottom_padding).max(1.0)
}

fn wrap_at_width(text: &str, width: f64, font_size: f64) -> Result<Vec<String>, WireglyphError> {
    wrap_packet_text(text, width.max(0.0), font_size)
}

fn text_bounds_height(font_size: f64) -> f64 {
    font_size * (1.0 + TEXT_DESCENT)
}

/// `measurePageHeader`: the title and description bands.
pub fn measure_page_header(
    packet: &NormalizedPacketDiagram,
    fonts: &FontSizes,
) -> Result<PageHeaderLayout, WireglyphError> {
    let text_width = usable_width() - 28.0;
    let title_lines = wrap_at_width(&packet.title, text_width, fonts.title)?;
    let meta_lines = wrap_at_width(packet.meta.as_deref().unwrap_or(""), text_width, fonts.meta)?;
    let title_height = t::TITLE_HEIGHT.max(
        page_header::title::PADDING_TOP
            + packet_text_block_height(
                &title_lines,
                fonts.title,
                fonts.title * page_header::title::LINE_HEIGHT,
            )
            + page_header::title::PADDING_BOTTOM,
    );
    let title_box = Rect {
        x: MARGIN_X,
        y: page_header::TOP,
        width: usable_width(),
        height: title_height,
    };
    let meta_height = t::META_HEIGHT.max(
        page_header::meta::PADDING_TOP
            + packet_text_block_height(
                &meta_lines,
                fonts.meta,
                fonts.meta * page_header::meta::LINE_HEIGHT,
            )
            + page_header::meta::PADDING_BOTTOM,
    );
    let meta_box = Rect {
        x: MARGIN_X,
        y: title_box.y + title_box.height,
        width: usable_width(),
        height: meta_height,
    };
    Ok(PageHeaderLayout {
        title_baseline_y: title_box.y + page_header::title::PADDING_TOP + fonts.title,
        title_lines,
        meta_baseline_y: meta_box.y + page_header::meta::PADDING_TOP + fonts.meta,
        meta_lines,
        body_start_y: meta_box.y + meta_box.height + page_header::BODY_GAP,
        title_box,
        meta_box,
    })
}

/// `measureFieldTextLayout`: wrapped label, size caption and value of one
/// field cell of `width`, and the row height they need. A label that cannot
/// stay readable in the cell (fewer than about four characters per line at
/// the smallest size) moves to a callout under the row.
pub fn measure_field_text_layout(
    field: &NormalizedPacketField,
    width: f64,
    fonts: &FontSizes,
    min_font_floor: f64,
    size_label: &str,
) -> Result<FieldTextLayout, WireglyphError> {
    let label_width = text_box_width(width, fonts.label, 10.0);
    let floor_chars_per_line = label_width / (1e-6_f64).max(min_font_floor * 0.62);
    let external_label = !js::trim(&field.label).is_empty()
        && measure_text_width(&field.label, min_font_floor) > label_width
        && floor_chars_per_line < 4.0;
    let fitted_label = fit_then_wrap(&field.label, label_width, fonts.label, min_font_floor)?;
    let label_font_size = if external_label {
        min_font_floor
    } else {
        fitted_label.font_size
    };
    let label_line_height = label_font_size * field_text::LABEL_LINE_HEIGHT;
    let label_lines = if external_label {
        Vec::new()
    } else {
        fitted_label.lines
    };
    let label_block_height = if external_label {
        0.0
    } else {
        packet_text_block_height(&label_lines, label_font_size, label_line_height)
    };
    let size_top = field_text::PADDING_TOP + label_block_height + field_text::GAP_AFTER_LABEL;
    // A cell narrower than its size caption would spill it into the next cell;
    // the ruler already states the width, so the caption is dropped.
    let show_size = !size_label.is_empty()
        && measure_text_width(size_label, fonts.size) <= text_box_width(width, fonts.size, 10.0);
    let size_block_height = if show_size {
        text_bounds_height(fonts.size)
    } else {
        0.0
    };
    let value_width = text_box_width(width, fonts.value, 10.0);
    let value = field.value.as_deref().filter(|v| !v.is_empty());
    let value_lines = match value {
        Some(v) => wrap_at_width(v, value_width, fonts.value)?,
        None => Vec::new(),
    };
    let value_line_height = fonts.value * field_text::LABEL_LINE_HEIGHT;
    let value_block_height = if value.is_some() {
        field_text::GAP_AFTER_SIZE
            + packet_text_block_height(&value_lines, fonts.value, value_line_height)
    } else {
        0.0
    };
    let value_baseline_offset =
        value.map(|_| size_top + size_block_height + field_text::GAP_AFTER_SIZE + fonts.value);
    let bottom_reserve = if field.detail.is_some() {
        field_text::PADDING_BOTTOM.max(field_text::DETAIL_BADGE_RESERVE)
    } else {
        field_text::PADDING_BOTTOM
    };
    Ok(FieldTextLayout {
        height: t::WRAP_FIELD_ROW_HEIGHT.max(
            field_text::PADDING_TOP
                + label_block_height
                + field_text::GAP_AFTER_LABEL
                + size_block_height
                + value_block_height
                + bottom_reserve,
        ),
        label_baseline_offset: field_text::PADDING_TOP + label_font_size,
        label_line_height,
        label_font_size,
        label_lines,
        external_label,
        size_baseline_offset: show_size.then_some(size_top + fonts.size),
        value_baseline_offset,
        value_font_size: fonts.value,
        value_lines,
    })
}

/// `fieldBoxInLine`: the box of `range` clipped to the line `line_start..=line_end`.
pub fn field_box_in_line(
    range: ByteRange,
    line_start: f64,
    line_end: f64,
    y: f64,
    height: f64,
) -> Rect {
    let cols = line_end - line_start + 1.0;
    let col_w = column_width(cols);
    let start = range.start.max(line_start);
    let end = range.end.min(line_end);
    Rect {
        x: MARGIN_X + (start - line_start) * col_w,
        y,
        width: (end - start + 1.0) * col_w,
        height,
    }
}

/// `intersect`: the part of `range` inside the line, if any.
pub fn intersect(range: ByteRange, line_start: f64, line_end: f64) -> Option<ByteRange> {
    let start = range.start.max(line_start);
    let end = range.end.min(line_end);
    (start <= end).then_some(ByteRange { start, end })
}

/// `fieldsInLine`: indices of the fields that touch the line.
pub fn fields_in_line(
    packet: &NormalizedPacketDiagram,
    line_start: f64,
    line_end: f64,
) -> Vec<usize> {
    (0..packet.fields.len())
        .filter(|&i| intersect(packet.fields[i].range, line_start, line_end).is_some())
        .collect()
}

/// `detailFieldsInLine`: indices of the fields with a detail panel that start in the line.
pub fn detail_fields_in_line(
    packet: &NormalizedPacketDiagram,
    line_start: f64,
    line_end: f64,
) -> Vec<usize> {
    (0..packet.fields.len())
        .filter(|&i| {
            let field = &packet.fields[i];
            field.detail.is_some()
                && field.range.start >= line_start
                && field.range.start <= line_end
        })
        .collect()
}

/// `B5` or `B5-8`. `formatRange`.
pub fn format_range(range: ByteRange) -> String {
    if range.start == range.end {
        format!("B{}", js_number(range.start))
    } else {
        format!("B{}-{}", js_number(range.start), js_number(range.end))
    }
}

/// `4B`. `rangeSize`.
pub fn range_size(range: ByteRange) -> String {
    format!("{}B", js_number(range.end - range.start + 1.0))
}

struct PanelInfo {
    field: usize,
    x: f64,
    width: f64,
    measure: DetailPanelMeasure,
    source: Point,
}

struct Lane {
    panels: Vec<PanelInfo>,
    height: f64,
}

/// `layoutLineGroup`: the ruler, field row, callouts, detail lanes and
/// connectors of the columns `line_start..=line_end`, starting at `y`.
/// `lane_slice` places only some of the detail lanes (the rest go to the next
/// page), and the field row only if `include_field`.
#[allow(
    clippy::expect_used,
    reason = "invariant: panels belong to fields with details"
)]
pub fn layout_line_group(
    packet: &NormalizedPacketDiagram,
    line_start: f64,
    line_end: f64,
    y: f64,
    lane_slice: Option<LaneSlice>,
    fonts: &FontSizes,
    min_font_floor: f64,
) -> Result<LineGroupLayout, WireglyphError> {
    struct Entry {
        field: usize,
        segment: ByteRange,
        text: FieldTextLayout,
    }

    let include_field = lane_slice.is_none_or(|slice| slice.include_field);
    let ruler_mode = RulerMode::of(packet.ruler.as_deref());
    let field_y = y + if include_field { t::RULER_HEIGHT } else { 0.0 };

    let mut entries = Vec::new();
    for index in fields_in_line(packet, line_start, line_end) {
        let field = &packet.fields[index];
        let Some(segment) = intersect(field.range, line_start, line_end) else {
            continue;
        };
        let bounds = field_box_in_line(
            segment,
            line_start,
            line_end,
            field_y,
            t::WRAP_FIELD_ROW_HEIGHT,
        );
        let size_label = field
            .size_label
            .clone()
            .unwrap_or_else(|| range_size(segment));
        let text =
            measure_field_text_layout(field, bounds.width, fonts, min_font_floor, &size_label)?;
        entries.push(Entry {
            field: index,
            segment,
            text,
        });
    }
    let field_row_height = entries.iter().fold(t::WRAP_FIELD_ROW_HEIGHT, |max, entry| {
        max.max(entry.text.height)
    });
    let fields: Vec<PlacedFieldLayout> = if include_field {
        entries
            .into_iter()
            .map(|entry| PlacedFieldLayout {
                field: entry.field,
                bounds: field_box_in_line(
                    entry.segment,
                    line_start,
                    line_end,
                    field_y,
                    field_row_height,
                ),
                source_range: packet.fields[entry.field].range,
                text: entry.text,
            })
            .collect()
    } else {
        Vec::new()
    };

    let details = detail_fields_in_line(packet, line_start, line_end);
    let mut group_height = if include_field {
        t::RULER_HEIGHT + field_row_height
    } else {
        0.0
    };
    let mut lane_count = 0;
    let mut connectors = Vec::new();
    let mut panels = Vec::new();
    let (callouts, callouts_height) = if include_field {
        layout_field_callouts(
            packet,
            &fields,
            field_y + field_row_height,
            fonts,
            group_height,
        )
    } else {
        (Vec::new(), group_height)
    };
    group_height = callouts_height;

    if !details.is_empty() {
        let cols = line_end - line_start + 1.0;
        let col_w = column_width(cols);
        let mut infos: Vec<PanelInfo> = Vec::new();

        for &index in &details {
            let field = &packet.fields[index];
            let Some(detail) = &field.detail else {
                continue;
            };
            let range = detail.detail_range;
            let mut detail_x = MARGIN_X + (range.start - line_start) * col_w;
            let mut detail_w = (range.end - range.start + 1.0) * col_w;
            let bits_columns = effective_columns(detail.bits_columns);

            let min_cols = min_detail_columns(detail.bits_view, bits_columns);
            let min_width = min_cols * col_w;
            if detail_w < min_width {
                let (start, end) = compute_auto_detail_range(
                    range.start,
                    range.end,
                    line_start,
                    line_end,
                    min_cols,
                );
                detail_x = MARGIN_X + (start - line_start) * col_w;
                detail_w = (end - start + 1.0) * col_w;
            }

            let natural_w =
                natural_detail_width(&detail.bits, detail.bits_view, bits_columns, fonts);
            detail_w = detail_w.max(natural_w);
            if detail_x + detail_w > WIDTH {
                detail_w = (WIDTH - detail_x).max(1.0);
            }

            let title = if detail.bits_view == BitsView::Stack {
                format!("{} detail", field.label.replacen(" + ", " / ", 1))
            } else {
                format!("{} bit detail", field.label)
            };
            let measure = measure_detail_panel(&DetailPanelMeasureInput {
                bits: &detail.bits,
                bits_view: detail.bits_view,
                bits_columns,
                detail_width: detail_w,
                title: &title,
                source_label: &format_range(field.range),
                fonts,
            })?;
            let source_box =
                field_box_in_line(field.range, line_start, line_end, field_y, field_row_height);
            infos.push(PanelInfo {
                field: index,
                x: detail_x,
                width: detail_w,
                measure,
                source: Point {
                    x: source_box.x + source_box.width / 2.0,
                    y: if include_field {
                        source_box.y + source_box.height
                    } else {
                        y
                    },
                },
            });
        }

        infos.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let mut lanes: Vec<Lane> = Vec::new();
        let gap_x = 8.0;
        for panel in infos {
            let slot = lanes.iter().position(|lane| {
                !lane
                    .panels
                    .iter()
                    .any(|p| panel.x < p.x + p.width + gap_x && panel.x + panel.width + gap_x > p.x)
            });
            match slot {
                Some(i) => {
                    lanes[i].height = lanes[i].height.max(panel.measure.height);
                    lanes[i].panels.push(panel);
                }
                None => lanes.push(Lane {
                    height: panel.measure.height,
                    panels: vec![panel],
                }),
            }
        }
        lane_count = lanes.len();

        let selected: Vec<Lane> = match lane_slice {
            None => lanes,
            Some(slice) => lanes
                .into_iter()
                .skip(slice.start)
                .take(slice.count)
                .collect(),
        };
        let mut lane_ys = Vec::with_capacity(selected.len());
        let details_origin_y = if include_field {
            field_y + field_row_height + t::DETAIL_GAP
        } else {
            y + t::DETAIL_GAP
        };
        let mut cursor_y = details_origin_y;
        for lane in &selected {
            lane_ys.push(round_to_fixed(cursor_y, 2));
            cursor_y += lane.height + t::DETAIL_GAP;
        }
        group_height += cursor_y
            - if include_field {
                field_y + field_row_height
            } else {
                y
            };

        for (lane_index, lane) in selected.iter().enumerate() {
            let lane_y = lane_ys[lane_index];
            for panel in &lane.panels {
                let target = Point {
                    x: panel.x + panel.width / 2.0,
                    y: lane_y,
                };
                let mid_y =
                    panel.source.y + 28.0_f64.min(18.0_f64.max((target.y - panel.source.y) / 2.0));
                let detail = packet.fields[panel.field]
                    .detail
                    .as_ref()
                    .expect("panels belong to fields with details");
                if detail.connector != ConnectorKind::None {
                    let mut points = vec![
                        panel.source,
                        Point {
                            x: panel.source.x,
                            y: mid_y,
                        },
                    ];
                    if lane_index > 0 {
                        let earlier = selected[..lane_index].iter().flat_map(|l| &l.panels);
                        let left = earlier.clone().fold(f64::INFINITY, |m, p| m.min(p.x)) - gap_x;
                        let right =
                            earlier.fold(f64::NEG_INFINITY, |m, p| m.max(p.x + p.width)) + gap_x;
                        let distance = |x: f64| (panel.source.x - x).abs() + (target.x - x).abs();
                        let gutter_x = if distance(left) <= distance(right) {
                            left
                        } else {
                            right
                        };
                        let entry_y = target.y - t::DETAIL_GAP / 2.0;
                        points.push(Point {
                            x: gutter_x,
                            y: mid_y,
                        });
                        points.push(Point {
                            x: gutter_x,
                            y: entry_y,
                        });
                        points.push(Point {
                            x: target.x,
                            y: entry_y,
                        });
                    } else {
                        points.push(Point {
                            x: target.x,
                            y: mid_y,
                        });
                    }
                    points.push(target);
                    connectors.push(ConnectorLayout {
                        points,
                        kind: match detail.connector {
                            ConnectorKind::Dotted => ConnectorKind::Dotted,
                            ConnectorKind::Dashed => ConnectorKind::Dashed,
                            _ => ConnectorKind::Solid,
                        },
                    });
                }
                panels.push(DetailPanelPlacement {
                    field: panel.field,
                    x: panel.x,
                    y: lane_y,
                    width: panel.width,
                    measure: panel.measure.clone(),
                });
            }
        }
    }

    Ok(LineGroupLayout {
        include_field,
        ruler_mode,
        line_start,
        line_end,
        y,
        field_y,
        fields,
        connectors,
        panels,
        callouts,
        height: group_height,
        lane_count,
    })
}

const CALLOUT_TEXT_GAP: f64 = 18.0;
const CALLOUT_ROW_GAP: f64 = 8.0;
const CALLOUT_LEADER_GAP: f64 = 28.0;

/// `layoutFieldCallouts`: packs the external labels of a line group into rows
/// under the field row, each with a leader back to its cell. Returns the
/// callouts and the group height including them.
fn layout_field_callouts(
    packet: &NormalizedPacketDiagram,
    fields: &[PlacedFieldLayout],
    row_bottom: f64,
    fonts: &FontSizes,
    base_height: f64,
) -> (Vec<FieldCalloutLayout>, f64) {
    let mut entries: Vec<&PlacedFieldLayout> = fields
        .iter()
        .filter(|entry| entry.text.external_label)
        .collect();
    entries.sort_by(|a, b| {
        a.bounds
            .x
            .partial_cmp(&b.bounds.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if entries.is_empty() {
        return (Vec::new(), base_height);
    }

    let font_size = fonts.size;
    let row_height = font_size * 1.25 + CALLOUT_ROW_GAP;
    let left = MARGIN_X;
    let right = MARGIN_X + usable_width();
    let mut callouts = Vec::new();
    let mut x = left;
    let mut row = 0.0;
    let mut fresh_row = true;
    for (index, entry) in entries.iter().enumerate() {
        let label = &packet.fields[entry.field].label;
        let text_width = measure_text_width(label, font_size);
        let box_width = text_width.min(right - left);
        let target_x = entry.bounds.x + entry.bounds.width / 2.0;
        let clamp_left = |value: f64| value.max(left).min(right - box_width);
        // Each row starts under the cell it belongs to; leaders stay short.
        if fresh_row {
            x = clamp_left(target_x - box_width / 2.0);
            fresh_row = false;
        } else if x + box_width > right {
            row += 1.0;
            x = clamp_left(target_x - box_width / 2.0);
        }
        let centre_x = x + box_width / 2.0;
        let baseline_y = row_bottom + CALLOUT_LEADER_GAP + row * row_height + font_size;
        let text_top = baseline_y - font_size;
        // Staggered elbows keep neighbouring leaders apart.
        let elbow_y = row_bottom + 6.0 + (index % 4) as f64 * 6.0;
        callouts.push(FieldCalloutLayout {
            field: entry.field,
            text: label.clone(),
            font_size,
            x: centre_x,
            baseline_y,
            leader: vec![
                Point {
                    x: target_x,
                    y: row_bottom,
                },
                Point {
                    x: target_x,
                    y: elbow_y,
                },
                Point {
                    x: centre_x,
                    y: elbow_y,
                },
                Point {
                    x: centre_x,
                    y: text_top,
                },
            ],
        });
        x += box_width + CALLOUT_TEXT_GAP;
    }
    (
        callouts,
        base_height + CALLOUT_LEADER_GAP + (row + 1.0) * row_height,
    )
}

/// Where the line groups of a page start when the bands are not drawn.
pub const BODY_START_WITHOUT_BANDS: f64 = page_header::TOP;

/// `layoutPacketPages`: resolves the theme of `options`, then lays out.
pub fn layout_packet_pages(
    packet: &NormalizedPacketDiagram,
    options: &RenderOptions,
) -> Result<Vec<PacketPageLayout>, WireglyphError> {
    let theme = resolve_packet_theme(options)?;
    layout_packet_pages_with_theme(packet, options, &theme)
}

/// `layoutPacketPagesRaw`: line groups placed top to bottom; with
/// `paginate`, a group that does not fit starts a new page, and a group with
/// detail lanes is split between pages lane by lane.
pub fn layout_packet_pages_with_theme(
    packet: &NormalizedPacketDiagram,
    options: &RenderOptions,
    theme: &ResolvedPacketTheme,
) -> Result<Vec<PacketPageLayout>, WireglyphError> {
    let fonts = theme.fonts;
    let min_font_floor = theme.min_font_floor;
    let wrap = match packet.wrap {
        Some(Wrap::Columns(n)) => n,
        _ => packet.cols,
    };
    if wrap.is_nan() || wrap <= 0.0 {
        return Err(WireglyphError::plain(format!(
            "PKT_E308: wrap must be positive, got {}",
            js_number(wrap)
        )));
    }
    let header = if options.bands {
        Some(measure_page_header(packet, &fonts)?)
    } else {
        None
    };
    let body_start_y = header
        .as_ref()
        .map_or(BODY_START_WITHOUT_BANDS, |h| h.body_start_y);
    let total_height_uu = options.content_height_mm * PACKET_PT_PER_MM * PACKET_PRINT_FONT_SCALE;
    let budget = if options.paginate {
        (total_height_uu - body_start_y - BOTTOM_PADDING).max(1.0)
    } else {
        f64::INFINITY
    };

    let mut layout = Paginator {
        packet,
        options,
        theme,
        header,
        paginate: options.paginate,
        body_start_y,
        content_bottom_y: body_start_y + budget,
        pages: Vec::new(),
        body: Vec::new(),
        y: body_start_y,
        used: body_start_y,
        page_index: 1,
    };

    let mut line_start = 1.0;
    while line_start <= packet.cols {
        let line_end = packet.cols.min(line_start + wrap - 1.0);
        let probe = layout_line_group(
            packet,
            line_start,
            line_end,
            layout.y,
            None,
            &fonts,
            min_font_floor,
        )?;
        let total_lanes = probe.lane_count;
        if total_lanes == 0 {
            if options.paginate && probe.height > budget {
                return Err(oversized(
                    packet,
                    line_start,
                    line_end,
                    probe.height,
                    budget,
                ));
            }
            let placed = probe;
            layout.commit(placed, line_start, line_end, 0, 0, true)?;
            line_start += wrap;
            continue;
        }

        let mut lane_start = 0;
        let mut field_placed = false;
        while !field_placed || lane_start < total_lanes {
            let include_field = !field_placed;
            let first_lane = if include_field { 0 } else { lane_start };
            let mut count = if include_field {
                total_lanes
            } else {
                total_lanes - lane_start
            };
            let mut placed =
                layout.place(line_start, line_end, first_lane, count, include_field)?;
            while options.paginate && placed.height > budget && count > usize::from(!include_field)
            {
                count -= 1;
                placed = layout.place(line_start, line_end, first_lane, count, include_field)?;
            }
            if options.paginate && placed.height > budget {
                return Err(oversized(
                    packet,
                    line_start,
                    line_end,
                    placed.height,
                    budget,
                ));
            }
            layout.commit(
                placed,
                line_start,
                line_end,
                first_lane,
                count,
                include_field,
            )?;
            field_placed = true;
            if !(include_field && count == 0) {
                lane_start += count;
            }
        }
        line_start += wrap;
    }
    layout.flush();
    Ok(layout.pages)
}

fn oversized(
    packet: &NormalizedPacketDiagram,
    line_start: f64,
    line_end: f64,
    height: f64,
    budget: f64,
) -> WireglyphError {
    WireglyphError::plain(format!(
        "PKT_E306: packet \"{}\" line group {}-{} exceeds a readable page body budget (height {} > {}). Reduce wrap columns or detail density.",
        packet.title,
        js_number(line_start),
        js_number(line_end),
        js_number(height),
        js_number(budget)
    ))
}

/// The page being filled while the line groups are placed.
struct Paginator<'a> {
    packet: &'a NormalizedPacketDiagram,
    options: &'a RenderOptions,
    theme: &'a ResolvedPacketTheme,
    header: Option<PageHeaderLayout>,
    paginate: bool,
    body_start_y: f64,
    content_bottom_y: f64,
    pages: Vec<PacketPageLayout>,
    body: Vec<LineGroupLayout>,
    y: f64,
    used: f64,
    page_index: usize,
}

impl Paginator<'_> {
    /// `placeLineSlice` at the current `y`.
    fn place(
        &self,
        line_start: f64,
        line_end: f64,
        lane_start: usize,
        count: usize,
        include_field: bool,
    ) -> Result<LineGroupLayout, WireglyphError> {
        layout_line_group(
            self.packet,
            line_start,
            line_end,
            self.y,
            Some(LaneSlice {
                start: lane_start,
                count,
                include_field,
            }),
            &self.theme.fonts,
            self.theme.min_font_floor,
        )
    }

    /// `flushPage`.
    fn flush(&mut self) {
        let slices = std::mem::take(&mut self.body);
        let byte_ranges = slices
            .iter()
            .map(|slice| ByteRange {
                start: slice.line_start,
                end: slice.line_end,
            })
            .collect();
        self.pages.push(PacketPageLayout {
            header: self.header.clone(),
            slices,
            height: self.used + BOTTOM_PADDING,
            page_index: self.page_index,
            byte_ranges,
            width_mode: self.options.width_mode,
            standalone: self.options.standalone,
            id_prefix: self.options.id_prefix.clone(),
            content_width_mm: self.options.content_width_mm,
            fonts: self.theme.fonts,
            font_family: self.theme.font_family.clone(),
            colors: self.theme.colors,
        });
    }

    /// `commitPlaced`: adds the group to the page, after starting a new page
    /// (and placing the group again at its top) if it does not fit.
    fn commit(
        &mut self,
        placed: LineGroupLayout,
        line_start: f64,
        line_end: f64,
        lane_start: usize,
        count: usize,
        include_field: bool,
    ) -> Result<(), WireglyphError> {
        let mut next = placed;
        if self.paginate && !self.body.is_empty() && self.used + next.height > self.content_bottom_y
        {
            self.flush();
            self.page_index += 1;
            self.y = self.body_start_y;
            self.used = self.y;
            next = self.place(line_start, line_end, lane_start, count, include_field)?;
        }
        self.y += next.height + LINE_GROUP_GAP;
        self.used = self.y;
        self.body.push(next);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NormalizedPacketBit, NormalizedPacketDetail, PresetName};

    fn field(start: f64, end: f64, label: &str) -> NormalizedPacketField {
        NormalizedPacketField {
            range: ByteRange { start, end },
            label: label.into(),
            value: None,
            size_label: None,
            preset: PresetName::Data,
            role: "r".into(),
            detail: None,
        }
    }

    fn packet(
        cols: f64,
        wrap: Option<Wrap>,
        fields: Vec<NormalizedPacketField>,
    ) -> NormalizedPacketDiagram {
        NormalizedPacketDiagram {
            title: "T".into(),
            meta: None,
            cols,
            wrap,
            ruler: Some("byte".into()),
            numbering: None,
            diagram_renderer: Some("svg-parity".into()),
            fields,
        }
    }

    fn with_detail(
        mut f: NormalizedPacketField,
        view: BitsView,
        bits: usize,
    ) -> NormalizedPacketField {
        f.detail = Some(NormalizedPacketDetail {
            bits_view: view,
            detail_range: f.range,
            connector: ConnectorKind::Solid,
            bits: (0..bits)
                .map(|i| NormalizedPacketBit {
                    range: format!("b{i}"),
                    label: format!("F{i}"),
                    value: None,
                    width_label: None,
                    preset: PresetName::Data,
                    role: "x".into(),
                })
                .collect(),
            bits_columns: None,
            bit_order: None,
        });
        f
    }

    fn defaults() -> (RenderOptions, ResolvedPacketTheme) {
        let options = RenderOptions {
            standalone: true,
            ..RenderOptions::default()
        };
        let theme = resolve_packet_theme(&options).unwrap();
        (options, theme)
    }

    #[test]
    fn ranges_clip_to_the_line() {
        let range = ByteRange {
            start: 3.0,
            end: 12.0,
        };
        assert_eq!(
            intersect(range, 1.0, 8.0),
            Some(ByteRange {
                start: 3.0,
                end: 8.0
            })
        );
        assert_eq!(intersect(range, 13.0, 16.0), None);
        let b = field_box_in_line(range, 1.0, 8.0, 50.0, 82.0);
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (20.0 + 2.0 * 145.0, 50.0, 6.0 * 145.0, 82.0)
        );
        assert_eq!(format_range(range), "B3-12");
        assert_eq!(
            format_range(ByteRange {
                start: 4.0,
                end: 4.0
            }),
            "B4"
        );
        assert_eq!(range_size(range), "10B");
    }

    #[test]
    fn a_short_packet_is_one_page_of_one_group() {
        let (options, theme) = defaults();
        let p = packet(
            8.0,
            Some(Wrap::None),
            vec![field(1.0, 4.0, "Src"), field(5.0, 8.0, "Dst")],
        );
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        assert_eq!(pages.len(), 1);
        let page = &pages[0];
        assert_eq!(page.page_index, 1);
        assert_eq!(page.slices.len(), 1);
        let group = &page.slices[0];
        assert_eq!(group.fields.len(), 2);
        assert_eq!(group.lane_count, 0);
        assert_eq!(group.ruler_mode, RulerMode::Byte);
        let header = page.header.as_ref().unwrap();
        assert_eq!(group.y, header.body_start_y);
        assert_eq!(
            page.height,
            group.y + group.height + LINE_GROUP_GAP + BOTTOM_PADDING
        );
        assert_eq!(
            page.byte_ranges,
            [ByteRange {
                start: 1.0,
                end: 8.0
            }]
        );
        assert_eq!(
            group.height,
            t::RULER_HEIGHT + group.fields[0].bounds.height
        );
    }

    #[test]
    fn without_bands_the_body_starts_at_the_top_margin() {
        let (mut options, theme) = defaults();
        options.bands = false;
        let p = packet(8.0, Some(Wrap::None), vec![field(1.0, 8.0, "All")]);
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        assert!(pages[0].header.is_none());
        assert_eq!(pages[0].slices[0].y, BODY_START_WITHOUT_BANDS);
    }

    #[test]
    fn wrap_makes_one_group_per_line() {
        let (options, theme) = defaults();
        let p = packet(
            32.0,
            Some(Wrap::Columns(16.0)),
            vec![field(1.0, 16.0, "A"), field(17.0, 32.0, "B")],
        );
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        let ranges: Vec<_> = pages[0]
            .slices
            .iter()
            .map(|s| (s.line_start, s.line_end))
            .collect();
        assert_eq!(ranges, [(1.0, 16.0), (17.0, 32.0)]);
        assert_eq!(
            pages[0].slices[1].y,
            pages[0].slices[0].y + pages[0].slices[0].height + LINE_GROUP_GAP
        );
    }

    #[test]
    fn a_narrow_cell_moves_its_label_to_a_callout() {
        let (options, theme) = defaults();
        let p = packet(
            64.0,
            Some(Wrap::None),
            vec![field(1.0, 1.0, "RXNEIE"), field(2.0, 64.0, "Rest")],
        );
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        let group = &pages[0].slices[0];
        assert!(group.fields[0].text.external_label);
        assert!(group.fields[0].text.label_lines.is_empty());
        assert_eq!(group.callouts.len(), 1);
        let callout = &group.callouts[0];
        assert_eq!(callout.text, "RXNEIE");
        assert_eq!(callout.leader.len(), 4);
        assert!(!group.fields[1].text.external_label);
    }

    #[test]
    fn detail_panels_go_below_the_row_with_a_connector() {
        let (options, theme) = defaults();
        let p = packet(
            8.0,
            Some(Wrap::None),
            vec![
                with_detail(field(1.0, 2.0, "Flags"), BitsView::Grid, 8),
                field(3.0, 8.0, "Rest"),
            ],
        );
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        let group = &pages[0].slices[0];
        assert_eq!(group.lane_count, 1);
        assert_eq!(group.panels.len(), 1);
        assert_eq!(group.connectors.len(), 1);
        let panel = &group.panels[0];
        let row_bottom = group.fields[0].bounds.y + group.fields[0].bounds.height;
        assert_eq!(panel.y, round_to_fixed(row_bottom + t::DETAIL_GAP, 2));
        assert_eq!(group.connectors[0].points.len(), 4);
        assert_eq!(group.connectors[0].kind, ConnectorKind::Solid);
        // The panel is at least as wide as the minimum for its view and fits the drawing.
        assert!(panel.x >= MARGIN_X && panel.x + panel.width <= WIDTH + 1e-9);
        assert_eq!(
            group.height,
            t::RULER_HEIGHT
                + group.fields[0].bounds.height
                + t::DETAIL_GAP
                + panel.measure.height
                + t::DETAIL_GAP
        );
    }

    #[test]
    fn overlapping_panels_use_separate_lanes_and_elbow_connectors() {
        let (options, theme) = defaults();
        let p = packet(
            8.0,
            Some(Wrap::None),
            vec![
                with_detail(field(1.0, 4.0, "A"), BitsView::Grid, 4),
                with_detail(field(3.0, 8.0, "B"), BitsView::Grid, 4),
            ],
        );
        // The fields overlap on purpose: the layout does not check ranges.
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        let group = &pages[0].slices[0];
        assert_eq!(group.lane_count, 2);
        assert_eq!(group.panels.len(), 2);
        assert!(group.panels[1].y > group.panels[0].y);
        // The second connector has two more bends to pass beside the first lane.
        assert_eq!(group.connectors[0].points.len(), 4);
        assert_eq!(group.connectors[1].points.len(), 6);
    }

    #[test]
    fn pagination_splits_between_groups_and_repeats_nothing() {
        let (mut options, _) = defaults();
        options.content_height_mm = 80.0;
        let theme = resolve_packet_theme(&options).unwrap();
        let fields: Vec<_> = (0..8)
            .map(|i| field(f64::from(i * 8 + 1), f64::from(i * 8 + 8), "F"))
            .collect();
        let p = packet(64.0, Some(Wrap::Columns(8.0)), fields);
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        assert!(pages.len() > 1, "{}", pages.len());
        let total: usize = pages.iter().map(|p| p.slices.len()).sum();
        assert_eq!(total, 8);
        for (i, page) in pages.iter().enumerate() {
            assert_eq!(page.page_index, i + 1);
            assert_eq!(page.slices[0].y, page.header.as_ref().unwrap().body_start_y);
        }
        // Without pagination everything stays on one page.
        options.paginate = false;
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].slices.len(), 8);
    }

    #[test]
    fn lanes_split_across_pages_and_the_field_row_stays_on_the_first() {
        let (mut options, _) = defaults();
        options.content_height_mm = 100.0;
        let theme = resolve_packet_theme(&options).unwrap();
        // Two stacked lanes of panels; the page cannot hold both.
        let fields = vec![
            with_detail(field(1.0, 4.0, "A"), BitsView::Grid, 8),
            with_detail(field(3.0, 8.0, "B"), BitsView::Grid, 8),
        ];
        let p = packet(8.0, Some(Wrap::None), fields);
        let pages = layout_packet_pages_with_theme(&p, &options, &theme).unwrap();
        assert!(pages.len() >= 2, "{}", pages.len());
        assert!(pages[0].slices[0].include_field);
        assert!(
            pages[1..]
                .iter()
                .all(|page| page.slices.iter().all(|s| !s.include_field))
        );
        let panels: usize = pages
            .iter()
            .flat_map(|p| &p.slices)
            .map(|s| s.panels.len())
            .sum();
        assert_eq!(panels, 2);
    }

    #[test]
    fn a_group_taller_than_a_page_is_an_error() {
        let (mut options, _) = defaults();
        options.content_height_mm = 20.0;
        let theme = resolve_packet_theme(&options).unwrap();
        let p = packet(8.0, Some(Wrap::None), vec![field(1.0, 8.0, "A")]);
        let e = layout_packet_pages_with_theme(&p, &options, &theme).unwrap_err();
        assert_eq!(e.code, None);
        assert!(
            e.message.starts_with(
                "PKT_E306: packet \"T\" line group 1-8 exceeds a readable page body budget (height "
            ),
            "{}",
            e.message
        );
        assert!(
            e.message
                .ends_with("). Reduce wrap columns or detail density.")
        );
    }

    #[test]
    fn page_budget_matches_the_content_box() {
        // 261 mm of a default page at the print scale, minus the header and padding.
        let budget = packet_page_content_budget_height(100.0, 20.0, 261.0);
        assert!((budget - (1740.0 - 120.0)).abs() < 1e-9);
        assert_eq!(packet_page_content_budget_height(5000.0, 20.0, 261.0), 1.0);
    }

    #[test]
    fn page_headers_wrap_title_and_meta() {
        let (_, theme) = defaults();
        let mut p = packet(8.0, Some(Wrap::None), vec![field(1.0, 8.0, "A")]);
        let plain = measure_page_header(&p, &theme.fonts).unwrap();
        assert!(plain.title_box.height >= t::TITLE_HEIGHT);
        assert!(plain.meta_box.height >= t::META_HEIGHT);
        assert_eq!(plain.meta_lines, [""]);
        p.title = "A title long enough to wrap ".repeat(6);
        p.meta = Some("meta ".repeat(80));
        let wrapped = measure_page_header(&p, &theme.fonts).unwrap();
        assert!(wrapped.title_lines.len() > 1 && wrapped.meta_lines.len() > 1);
        assert!(wrapped.body_start_y > plain.body_start_y);
    }

    #[test]
    fn field_text_hides_the_size_caption_in_a_narrow_cell() {
        let (_, theme) = defaults();
        let f = field(1.0, 1.0, "A");
        let wide =
            measure_field_text_layout(&f, 145.0, &theme.fonts, theme.min_font_floor, "1B").unwrap();
        assert!(wide.size_baseline_offset.is_some());
        let narrow =
            measure_field_text_layout(&f, 20.0, &theme.fonts, theme.min_font_floor, "10000B")
                .unwrap();
        assert!(narrow.size_baseline_offset.is_none());
        assert_eq!(wide.height, t::WRAP_FIELD_ROW_HEIGHT.max(wide.height));
        let mut with_value = field(1.0, 1.0, "A");
        with_value.value = Some("0x1F".into());
        let valued =
            measure_field_text_layout(&with_value, 145.0, &theme.fonts, theme.min_font_floor, "1B")
                .unwrap();
        assert!(valued.value_baseline_offset.is_some());
        assert_eq!(valued.value_lines, ["0x1F"]);
    }

    #[test]
    fn a_zero_wrap_is_refused_instead_of_looping() {
        let (options, theme) = defaults();
        let p = packet(8.0, Some(Wrap::Columns(0.0)), vec![field(1.0, 8.0, "A")]);
        let e = layout_packet_pages_with_theme(&p, &options, &theme).unwrap_err();
        assert!(e.message.contains("wrap must be positive"));
    }
}
