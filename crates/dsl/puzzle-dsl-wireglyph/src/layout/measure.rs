// Ported from Wireglyph (not publicly available) src/layout/measure.ts (MIT, Copyright (c) sotola122)
//
//! Measurement of detail panels: the bit table (grid or stack) that hangs
//! below a field, with its header and badge.

use crate::diagnostics::WireglyphError;
use crate::layout::text::{
    measure_text_width, packet_text_block_height, text_box_width, wrap_packet_text,
};
use crate::layout::tokens::{
    DETAIL_HEADER_HEIGHT, DETAIL_PADDING_X, FontSizes, TEXT_DESCENT, badge, detail_panel,
};
use crate::model::{BitsView, DetailPanelMeasure, DetailRowLayout, NormalizedPacketBit};

/// The input of [`measure_detail_panel`] (`DetailPanelMeasureInput`).
#[derive(Debug)]
pub struct DetailPanelMeasureInput<'a> {
    pub bits: &'a [NormalizedPacketBit],
    pub bits_view: BitsView,
    pub bits_columns: Option<usize>,
    pub detail_width: f64,
    pub title: &'a str,
    pub source_label: &'a str,
    pub fonts: &'a FontSizes,
}

/// `bitsColumns` as a column count: a positive whole number, else absent. A
/// `bitsColumns:` value the original would turn into `NaN`, zero or a
/// fraction makes it loop or draw nonsense; here it counts as not given.
pub fn effective_columns(bits_columns: Option<f64>) -> Option<usize> {
    bits_columns
        .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0 && *n <= 1_000_000.0)
        .map(|n| n as usize)
}

/// The fewest columns a detail panel of this view may span. `minDetailColumns`.
pub fn min_detail_columns(bits_view: BitsView, bits_columns: Option<usize>) -> f64 {
    match bits_view {
        BitsView::Stack => 4.0,
        BitsView::Grid => 4.0_f64.max((bits_columns.unwrap_or(8) as f64 / 2.0).ceil()),
        BitsView::Detail => 3.0_f64.max(bits_columns.unwrap_or(4) as f64),
        _ => 3.0,
    }
}

/// Widens `source_start..=source_end` towards both ends of its line until it
/// spans `min_columns`, left first. `computeAutoDetailRange`.
pub fn compute_auto_detail_range(
    source_start: f64,
    source_end: f64,
    line_start: f64,
    line_end: f64,
    min_columns: f64,
) -> (f64, f64) {
    let (mut start, mut end) = (source_start, source_end);
    while end - start + 1.0 < min_columns {
        let can_expand_left = start > line_start;
        let can_expand_right = end < line_end;
        if !can_expand_left && !can_expand_right {
            break;
        }
        if can_expand_left {
            start -= 1.0;
        }
        if end - start + 1.0 < min_columns && can_expand_right {
            end += 1.0;
        }
    }
    (start, end)
}

fn text_bounds_height(font_size: f64) -> f64 {
    font_size * (1.0 + TEXT_DESCENT)
}

fn max_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(0.0, f64::max)
}

/// `measureDetailPanel`.
pub fn measure_detail_panel(
    input: &DetailPanelMeasureInput<'_>,
) -> Result<DetailPanelMeasure, WireglyphError> {
    let fonts = input.fonts;
    let badge_label = format!("from {}", input.source_label);
    let header = measure_detail_header(input.detail_width, input.title, &badge_label, fonts)?;
    let body_offset_y = header.header_height + detail_panel::BODY_GAP;
    let body_width = (input.detail_width - DETAIL_PADDING_X * 2.0).max(1.0);

    let (rows, columns, row_layouts, row_heights) = if input.bits_view == BitsView::Stack {
        let layouts = input
            .bits
            .iter()
            .map(|bit| measure_stack_bit(bit, body_width, fonts))
            .collect::<Result<Vec<_>, _>>()?;
        let heights = layouts.iter().map(|row| row.row_height).collect();
        (
            input.bits.len(),
            input.bits_columns.unwrap_or(4),
            layouts,
            heights,
        )
    } else {
        let columns = input
            .bits_columns
            .unwrap_or(if input.bits_view == BitsView::Grid {
                8
            } else {
                4
            });
        let cell_width = body_width / columns as f64;
        let rows = input.bits.len().div_ceil(columns).max(1);
        let mut layouts = Vec::new();
        let mut heights = Vec::new();
        for row in 0..rows {
            let from = (row * columns).min(input.bits.len());
            let to = ((row + 1) * columns).min(input.bits.len());
            let cells = input.bits[from..to]
                .iter()
                .map(|bit| measure_grid_cell(bit, cell_width, fonts))
                .collect::<Result<Vec<_>, _>>()?;
            heights.push(max_of(cells.iter().map(|cell| cell.row_height)));
            layouts.extend(cells);
        }
        (rows, columns, layouts, heights)
    };

    let body_height = row_heights
        .first()
        .copied()
        .unwrap_or(0.0)
        .max(row_heights.iter().fold(0.0, |sum, height| sum + height));
    let first = row_layouts.first();
    Ok(DetailPanelMeasure {
        width: input.detail_width,
        height: body_offset_y + body_height + detail_panel::BODY_PADDING_BOTTOM,
        header_height: header.header_height,
        body_offset_y,
        body_height,
        title_baseline_offset: header.title_baseline_offset,
        badge_height: header.badge_height,
        badge_y_offset: header.badge_y_offset,
        rows,
        row_height: max_of(row_heights.iter().copied()),
        primary_baseline_offset: first.map_or(0.0, |row| row.primary_baseline_offset),
        secondary_baseline_offset: first.and_then(|row| row.secondary_baseline_offset),
        value_baseline_offset: first.and_then(|row| row.value_baseline_offset),
        row_heights,
        bits_columns: columns,
        title_lines: header.title_lines,
        badge_label,
        header_stacked: header.header_stacked,
        row_layouts,
    })
}

struct DetailHeader {
    header_height: f64,
    title_baseline_offset: f64,
    badge_height: f64,
    badge_y_offset: f64,
    title_lines: Vec<String>,
    header_stacked: bool,
}

fn measure_detail_header(
    detail_width: f64,
    title: &str,
    badge_label: &str,
    fonts: &FontSizes,
) -> Result<DetailHeader, WireglyphError> {
    let badge_height =
        badge::MIN_HEIGHT.max(badge::PADDING_Y * 2.0 + text_bounds_height(fonts.badge));
    let badge_width =
        140.0_f64.min(70.0_f64.max(measure_text_width(badge_label, fonts.badge) + 16.0));
    let side_by_side_width = 14.0 + fonts.detail_title + 10.0 + badge_width + 14.0;
    let header_stacked = side_by_side_width > detail_width;
    let title_width = if header_stacked {
        detail_width - 28.0
    } else {
        detail_width - badge_width - 38.0
    };
    let title_lines = wrap_packet_text(title, title_width, fonts.detail_title)?;
    let title_height =
        packet_text_block_height(&title_lines, fonts.detail_title, fonts.detail_title * 1.25);
    let content_height = if header_stacked {
        title_height + 6.0 + badge_height
    } else {
        title_height.max(badge_height)
    };
    let header_height = DETAIL_HEADER_HEIGHT.max(
        detail_panel::HEADER_PADDING_TOP + content_height + detail_panel::HEADER_PADDING_BOTTOM,
    );
    Ok(DetailHeader {
        header_height,
        title_baseline_offset: detail_panel::HEADER_PADDING_TOP + fonts.detail_title,
        badge_height,
        badge_y_offset: if header_stacked {
            detail_panel::HEADER_PADDING_TOP + title_height + 6.0
        } else {
            detail_panel::HEADER_PADDING_TOP + (content_height - badge_height) / 2.0
        },
        title_lines,
        header_stacked,
    })
}

fn non_empty(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|v| !v.is_empty())
}

fn measure_grid_cell(
    bit: &NormalizedPacketBit,
    cell_width: f64,
    fonts: &FontSizes,
) -> Result<DetailRowLayout, WireglyphError> {
    let font_size = fonts.detail_body;
    let text_width = text_box_width(cell_width, font_size, 20.0);
    let range_lines = wrap_packet_text(&bit.range, text_width, font_size)?;
    let label_lines = wrap_packet_text(&bit.label, text_width, font_size)?;
    let value_lines = match non_empty(bit.value.as_ref()) {
        Some(value) => wrap_packet_text(value, text_width, font_size)?,
        None => Vec::new(),
    };
    let line_height = font_size * detail_panel::grid::LINE_HEIGHT;
    let range_height = packet_text_block_height(&range_lines, font_size, line_height);
    let label_height = packet_text_block_height(&label_lines, font_size, line_height);
    let value_height = if value_lines.is_empty() {
        0.0
    } else {
        packet_text_block_height(&value_lines, font_size, line_height)
    };
    let primary_baseline_offset = detail_panel::grid::PADDING_TOP + font_size;
    let secondary_baseline_offset = detail_panel::grid::PADDING_TOP + range_height + font_size;
    let value_baseline_offset = (!value_lines.is_empty())
        .then_some(detail_panel::grid::PADDING_TOP + range_height + label_height + font_size);
    Ok(DetailRowLayout {
        row_height: detail_panel::grid::PADDING_TOP
            + range_height
            + label_height
            + value_height
            + detail_panel::grid::PADDING_BOTTOM,
        primary_baseline_offset,
        secondary_baseline_offset: Some(secondary_baseline_offset),
        value_baseline_offset,
        range_lines,
        label_lines,
        value_lines,
        width_lines: Vec::new(),
    })
}

fn measure_stack_bit(
    bit: &NormalizedPacketBit,
    body_width: f64,
    fonts: &FontSizes,
) -> Result<DetailRowLayout, WireglyphError> {
    let c1 = body_width * 0.28;
    let c2 = body_width * 0.46;
    let label_width = text_box_width(c2, fonts.detail_stack, 24.0);
    let range_width = text_box_width(c1, fonts.detail_stack, 20.0);
    let width_width = text_box_width(body_width - c1 - c2, fonts.detail_stack, 22.0);
    let range_lines = wrap_packet_text(&bit.range, range_width, fonts.detail_stack)?;
    let label_lines = wrap_packet_text(&bit.label, label_width, fonts.detail_stack)?;
    let width_lines = wrap_packet_text(
        bit.width_label.as_deref().unwrap_or(""),
        width_width,
        fonts.detail_stack,
    )?;
    let value_lines = match non_empty(bit.value.as_ref()) {
        Some(value) => wrap_packet_text(value, label_width, fonts.detail_body)?,
        None => Vec::new(),
    };
    let stack_line_height = fonts.detail_stack * detail_panel::stack::VALUE_LINE_HEIGHT;
    let range_height =
        packet_text_block_height(&range_lines, fonts.detail_stack, stack_line_height);
    let label_height =
        packet_text_block_height(&label_lines, fonts.detail_stack, stack_line_height);
    let width_height =
        packet_text_block_height(&width_lines, fonts.detail_stack, stack_line_height);
    let primary_height = range_height.max(label_height).max(width_height);
    let value_height = if value_lines.is_empty() {
        0.0
    } else {
        packet_text_block_height(
            &value_lines,
            fonts.detail_body,
            fonts.detail_body * detail_panel::stack::VALUE_LINE_HEIGHT,
        )
    };
    let primary_baseline_offset = detail_panel::stack::PADDING_TOP + fonts.detail_stack;
    let value_baseline_offset = (!value_lines.is_empty())
        .then_some(detail_panel::stack::PADDING_TOP + primary_height + fonts.detail_body);
    Ok(DetailRowLayout {
        row_height: detail_panel::stack::PADDING_TOP
            + primary_height
            + value_height
            + detail_panel::stack::PADDING_BOTTOM,
        primary_baseline_offset,
        secondary_baseline_offset: None,
        value_baseline_offset,
        range_lines,
        label_lines,
        value_lines,
        width_lines,
    })
}

/// The width a detail panel needs to show its bits without wrapping.
/// `naturalDetailWidth`.
pub fn natural_detail_width(
    bits: &[NormalizedPacketBit],
    bits_view: BitsView,
    bits_columns: Option<usize>,
    fonts: &FontSizes,
) -> f64 {
    if bits_view == BitsView::Stack {
        let mut body: f64 = 0.0;
        for bit in bits {
            let range_w = measure_text_width(&bit.range, fonts.detail_stack) + 20.0;
            let label_w = measure_text_width(&bit.label, fonts.detail_stack) + 24.0;
            let width_w =
                measure_text_width(bit.width_label.as_deref().unwrap_or(""), fonts.detail_stack)
                    + 22.0;
            let value_w = match non_empty(bit.value.as_ref()) {
                Some(value) => measure_text_width(value, fonts.detail_body) + 24.0,
                None => 0.0,
            };
            body = body
                .max(range_w / 0.28)
                .max(label_w.max(value_w) / 0.46)
                .max(width_w / 0.26);
        }
        return body + DETAIL_PADDING_X * 2.0;
    }
    let columns = bits_columns.unwrap_or(if bits_view == BitsView::Grid { 8 } else { 4 });
    let mut cell: f64 = 0.0;
    for bit in bits {
        cell = cell
            .max(measure_text_width(&bit.range, fonts.detail_body) + 20.0)
            .max(measure_text_width(&bit.label, fonts.detail_body) + 20.0)
            .max(match non_empty(bit.value.as_ref()) {
                Some(value) => measure_text_width(value, fonts.detail_body) + 20.0,
                None => 0.0,
            });
    }
    cell * columns as f64 + DETAIL_PADDING_X * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PresetName;

    fn bit(range: &str, label: &str, value: Option<&str>) -> NormalizedPacketBit {
        NormalizedPacketBit {
            range: range.into(),
            label: label.into(),
            value: value.map(Into::into),
            width_label: None,
            preset: PresetName::Data,
            role: "x".into(),
        }
    }

    fn fonts() -> FontSizes {
        FontSizes {
            title: 28.0,
            meta: 20.0,
            ruler: 17.0,
            label: 22.0,
            size: 19.0,
            value: 20.0,
            detail_title: 23.0,
            detail_body: 19.0,
            detail_stack: 20.0,
            badge: 19.0,
        }
    }

    #[test]
    fn column_counts_are_positive_whole_numbers() {
        assert_eq!(effective_columns(Some(8.0)), Some(8));
        for bad in [0.0, -1.0, 2.5, f64::NAN, f64::INFINITY] {
            assert_eq!(effective_columns(Some(bad)), None, "{bad}");
        }
        assert_eq!(effective_columns(None), None);
    }

    #[test]
    fn minimum_detail_columns_depend_on_the_view() {
        assert_eq!(min_detail_columns(BitsView::Stack, Some(9)), 4.0);
        assert_eq!(min_detail_columns(BitsView::Grid, None), 4.0);
        assert_eq!(min_detail_columns(BitsView::Grid, Some(16)), 8.0);
        assert_eq!(min_detail_columns(BitsView::Grid, Some(5)), 4.0);
        assert_eq!(min_detail_columns(BitsView::Detail, None), 4.0);
        assert_eq!(min_detail_columns(BitsView::Detail, Some(2)), 3.0);
        assert_eq!(min_detail_columns(BitsView::Compact, Some(9)), 3.0);
    }

    #[test]
    fn the_auto_range_grows_left_first_then_right() {
        // 5 -> start 4 (2 wide) -> end 6 (3 wide) -> start 3 (4 wide).
        assert_eq!(
            compute_auto_detail_range(5.0, 5.0, 1.0, 16.0, 4.0),
            (3.0, 6.0)
        );
        assert_eq!(
            compute_auto_detail_range(1.0, 1.0, 1.0, 16.0, 3.0),
            (1.0, 3.0)
        );
        assert_eq!(
            compute_auto_detail_range(15.0, 16.0, 1.0, 16.0, 4.0),
            (13.0, 16.0)
        );
        // A line shorter than the minimum is filled and the loop stops.
        assert_eq!(
            compute_auto_detail_range(2.0, 2.0, 1.0, 3.0, 8.0),
            (1.0, 3.0)
        );
    }

    #[test]
    fn a_grid_panel_has_one_row_per_columns_bits() {
        let bits: Vec<_> = (0..10)
            .map(|i| {
                bit(
                    &format!("b{i}"),
                    &format!("F{i}"),
                    if i == 0 { Some("1") } else { None },
                )
            })
            .collect();
        let measure = measure_detail_panel(&DetailPanelMeasureInput {
            bits: &bits,
            bits_view: BitsView::Grid,
            bits_columns: Some(4),
            detail_width: 600.0,
            title: "Flags bit detail",
            source_label: "B1-2",
            fonts: &fonts(),
        })
        .unwrap();
        assert_eq!((measure.rows, measure.bits_columns), (3, 4));
        assert_eq!(measure.row_layouts.len(), 10);
        assert_eq!(measure.row_heights.len(), 3);
        assert_eq!(measure.badge_label, "from B1-2");
        assert!(measure.row_layouts[0].value_baseline_offset.is_some());
        assert!(measure.row_layouts[1].value_baseline_offset.is_none());
        assert!(!measure.header_stacked);
        let total: f64 = measure.row_heights.iter().sum();
        assert_eq!(measure.body_height, total);
        assert_eq!(
            measure.height,
            measure.body_offset_y + total + detail_panel::BODY_PADDING_BOTTOM
        );
    }

    #[test]
    fn a_narrow_panel_stacks_its_header() {
        let bits = [bit("b0", "x", None)];
        let measure = measure_detail_panel(&DetailPanelMeasureInput {
            bits: &bits,
            bits_view: BitsView::Stack,
            bits_columns: None,
            detail_width: 120.0,
            title: "Title",
            source_label: "B1",
            fonts: &fonts(),
        })
        .unwrap();
        assert!(measure.header_stacked);
        assert_eq!(measure.rows, 1);
        assert_eq!(measure.bits_columns, 4);
        assert!(measure.row_layouts[0].secondary_baseline_offset.is_none());
    }

    #[test]
    fn an_empty_panel_has_one_row_of_no_cells() {
        let measure = measure_detail_panel(&DetailPanelMeasureInput {
            bits: &[],
            bits_view: BitsView::Grid,
            bits_columns: None,
            detail_width: 600.0,
            title: "T",
            source_label: "B1",
            fonts: &fonts(),
        })
        .unwrap();
        assert_eq!((measure.rows, measure.row_heights.clone()), (1, vec![0.0]));
        assert_eq!(measure.primary_baseline_offset, 0.0);
    }

    #[test]
    fn natural_widths_follow_the_widest_cell() {
        let f = fonts();
        let bits = [
            bit("b0", "A longer label", Some("0x1F")),
            bit("b1", "x", None),
        ];
        let grid = natural_detail_width(&bits, BitsView::Grid, Some(2), &f);
        let widest = measure_text_width("A longer label", f.detail_body) + 20.0;
        assert_eq!(grid, widest * 2.0 + 28.0);
        let stack = natural_detail_width(&bits, BitsView::Stack, None, &f);
        let label = (measure_text_width("A longer label", f.detail_stack) + 24.0) / 0.46;
        assert!(stack >= label + 28.0);
        assert_eq!(natural_detail_width(&[], BitsView::Stack, None, &f), 28.0);
    }
}
