// Ported from sotola122/beautiful-mermaid src/xychart/layout.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use puzzle_dsl_core::{js_number, to_fixed};

use super::types::{
    AxisTick, AxisTitle, GridLine, LegendItem, LinePoint, PlotArea, PositionedAxis, PositionedBar,
    PositionedLine, PositionedTitle, PositionedXyChart, SeriesType, TextAnchor, XyChart,
};
use crate::text::measure_text_width;

const PLOT_WIDTH: f64 = 600.0;
const PLOT_HEIGHT: f64 = 340.0;
const PADDING: f64 = 22.0;
const TITLE_FONT_SIZE: f64 = 18.0;
const TITLE_HEIGHT: f64 = 42.0;
const AXIS_LABEL_FONT_SIZE: f64 = 14.0;
const AXIS_LABEL_FONT_WEIGHT: f64 = 400.0;
const X_LABEL_HEIGHT: f64 = 38.0;
const Y_LABEL_WIDTH: f64 = 58.0;
const Y_LABEL_GAP: f64 = 18.0;
const AXIS_TITLE_PAD: f64 = 30.0;
const TICK_LENGTH: f64 = 4.0;
const BAR_PAD_RATIO: f64 = 0.2;
const BAR_GROUP_GAP: f64 = 0.0;
const MAX_BAR_WIDTH: f64 = 40.0;
const LEGEND_FONT_SIZE: f64 = 14.0;
const LEGEND_FONT_WEIGHT: f64 = 400.0;
const LEGEND_HEIGHT: f64 = 28.0;
const LEGEND_SWATCH_W: f64 = 14.0;
const LEGEND_GAP: f64 = 6.0;
const LEGEND_ITEM_GAP: f64 = 16.0;

/// `layoutXYChart`.
pub fn layout_xychart(chart: &XyChart) -> PositionedXyChart {
    if chart.horizontal {
        layout_horizontal(chart)
    } else {
        layout_vertical(chart)
    }
}

fn js_max(values: impl Iterator<Item = f64>, init: f64) -> f64 {
    values.fold(init, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.max(b)
        }
    })
}

#[allow(clippy::expect_used, reason = "invariant: y range")]
fn layout_vertical(chart: &XyChart) -> PositionedXyChart {
    let has_title = chart.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_x_title = chart.x_axis.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_y_title = chart.y_axis.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_legend = chart.series.len() > 1;

    let (y_min, y_max) = chart.y_axis.range.expect("y range");
    let y_ticks = nice_tick_values(y_min, y_max);
    let max_y_label_width = js_max(
        y_ticks.iter().map(|&v| {
            measure_text_width(
                &format_tick_value(v),
                AXIS_LABEL_FONT_SIZE,
                AXIS_LABEL_FONT_WEIGHT,
            )
        }),
        f64::NEG_INFINITY,
    )
    .max(Y_LABEL_WIDTH);

    let top = PADDING
        + if has_title { TITLE_HEIGHT } else { 0.0 }
        + if has_legend { LEGEND_HEIGHT } else { 0.0 };
    let bottom = PADDING + X_LABEL_HEIGHT + if has_x_title { AXIS_TITLE_PAD } else { 0.0 };
    let left =
        PADDING + max_y_label_width + Y_LABEL_GAP + if has_y_title { AXIS_TITLE_PAD } else { 0.0 };
    let right = PADDING;

    let plot_w = PLOT_WIDTH;
    let plot_h = PLOT_HEIGHT;
    let total_w = left + plot_w + right;
    let total_h = top + plot_h + bottom;
    let plot_area = PlotArea {
        x: left,
        y: top,
        width: plot_w,
        height: plot_h,
    };

    let data_count = get_data_count(chart);
    let x_scale = |i: usize| left + (i as f64 + 0.5) * (plot_w / data_count as f64);
    let band_width = plot_w / data_count as f64;
    let y_scale = |v: f64| {
        let d = y_max - y_min;
        let t = (v - y_min) / if d == 0.0 || d.is_nan() { 1.0 } else { d };
        top + plot_h - t * plot_h
    };

    let x_ticks = build_x_ticks(chart, &x_scale, top + plot_h);
    let y_axis_ticks: Vec<AxisTick> = y_ticks
        .iter()
        .map(|&v| AxisTick {
            label: format_tick_value(v),
            x: left,
            y: y_scale(v),
            tx: left - TICK_LENGTH,
            ty: y_scale(v),
            label_x: left - Y_LABEL_GAP,
            label_y: y_scale(v),
            text_anchor: TextAnchor::End,
        })
        .collect();
    let grid_lines: Vec<GridLine> = y_ticks
        .iter()
        .map(|&v| GridLine {
            x1: left,
            y1: y_scale(v),
            x2: left + plot_w,
            y2: y_scale(v),
        })
        .collect();

    let cat_labels = get_category_labels(chart, data_count);
    let color_map: Vec<usize> = (0..chart.series.len()).collect();
    let bars = layout_bars(
        chart,
        &x_scale,
        &y_scale,
        band_width,
        y_min,
        &cat_labels,
        &color_map,
    );
    let lines = layout_lines(chart, &x_scale, &y_scale, &cat_labels, &color_map);

    let legend_y = PADDING + if has_title { TITLE_HEIGHT } else { 0.0 } + LEGEND_HEIGHT / 2.0;
    let legend = if has_legend {
        build_legend_items(chart, total_w / 2.0, legend_y, &color_map)
    } else {
        Vec::new()
    };

    let x_axis = PositionedAxis {
        ticks: x_ticks,
        line: (left, top + plot_h, left + plot_w, top + plot_h),
        title: has_x_title.then(|| AxisTitle {
            text: chart.x_axis.title.clone().unwrap_or_default(),
            x: left + plot_w / 2.0,
            y: total_h - PADDING,
            rotate: None,
        }),
    };
    let y_axis = PositionedAxis {
        ticks: y_axis_ticks,
        line: (left, top, left, top + plot_h),
        title: has_y_title.then(|| AxisTitle {
            text: chart.y_axis.title.clone().unwrap_or_default(),
            x: PADDING + 4.0,
            y: top + plot_h / 2.0,
            rotate: Some(-90.0),
        }),
    };
    let title = has_title.then(|| PositionedTitle {
        text: chart.title.clone().unwrap_or_default(),
        x: total_w / 2.0,
        y: PADDING + TITLE_FONT_SIZE,
    });

    PositionedXyChart {
        width: total_w,
        height: total_h,
        horizontal: false,
        title,
        x_axis,
        y_axis,
        plot_area,
        bars,
        lines,
        grid_lines,
        legend,
    }
}

#[allow(clippy::expect_used, reason = "invariant: y range")]
fn layout_horizontal(chart: &XyChart) -> PositionedXyChart {
    let has_title = chart.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_x_title = chart.x_axis.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_y_title = chart.y_axis.title.as_deref().is_some_and(|t| !t.is_empty());
    let has_legend = chart.series.len() > 1;

    let (y_min, y_max) = chart.y_axis.range.expect("y range");
    let value_ticks = nice_tick_values(y_min, y_max);

    let data_count = get_data_count(chart);
    let cat_labels = get_category_labels(chart, data_count);
    let max_cat_label_width = js_max(
        cat_labels
            .iter()
            .map(|l| measure_text_width(l, AXIS_LABEL_FONT_SIZE, AXIS_LABEL_FONT_WEIGHT)),
        f64::NEG_INFINITY,
    )
    .max(40.0);

    let top = PADDING
        + if has_title { TITLE_HEIGHT } else { 0.0 }
        + if has_legend { LEGEND_HEIGHT } else { 0.0 };
    let bottom = PADDING + X_LABEL_HEIGHT + if has_y_title { AXIS_TITLE_PAD } else { 0.0 };
    let left = PADDING
        + max_cat_label_width
        + Y_LABEL_GAP
        + if has_x_title { AXIS_TITLE_PAD } else { 0.0 };
    let right = PADDING;

    let plot_w = PLOT_WIDTH;
    let plot_h = PLOT_HEIGHT;
    let total_w = left + plot_w + right;
    let total_h = top + plot_h + bottom;
    let plot_area = PlotArea {
        x: left,
        y: top,
        width: plot_w,
        height: plot_h,
    };

    let value_scale = |v: f64| {
        let d = y_max - y_min;
        let t = (v - y_min) / if d == 0.0 || d.is_nan() { 1.0 } else { d };
        left + t * plot_w
    };
    let band_height = plot_h / data_count as f64;
    let cat_scale = |i: usize| top + (i as f64 + 0.5) * band_height;

    let x_ticks: Vec<AxisTick> = value_ticks
        .iter()
        .map(|&v| AxisTick {
            label: format_tick_value(v),
            x: value_scale(v),
            y: top + plot_h,
            tx: value_scale(v),
            ty: top + plot_h + TICK_LENGTH,
            label_x: value_scale(v),
            label_y: top + plot_h + 18.0,
            text_anchor: TextAnchor::Middle,
        })
        .collect();
    let y_ticks: Vec<AxisTick> = cat_labels
        .iter()
        .enumerate()
        .map(|(i, label)| AxisTick {
            label: label.clone(),
            x: left,
            y: cat_scale(i),
            tx: left - TICK_LENGTH,
            ty: cat_scale(i),
            label_x: left - Y_LABEL_GAP,
            label_y: cat_scale(i),
            text_anchor: TextAnchor::End,
        })
        .collect();
    let grid_lines: Vec<GridLine> = value_ticks
        .iter()
        .map(|&v| GridLine {
            x1: value_scale(v),
            y1: top,
            x2: value_scale(v),
            y2: top + plot_h,
        })
        .collect();

    let color_map: Vec<usize> = (0..chart.series.len()).collect();

    let bar_count = chart
        .series
        .iter()
        .filter(|s| s.type_ == SeriesType::Bar)
        .count();
    let mut bars: Vec<PositionedBar> = Vec::new();
    if bar_count > 0 {
        let usable = band_height * (1.0 - BAR_PAD_RATIO);
        let raw = if bar_count > 1 {
            (usable - (bar_count as f64 - 1.0) * BAR_GROUP_GAP) / bar_count as f64
        } else {
            usable
        };
        let single = raw.min(MAX_BAR_WIDTH);
        let group_h = if bar_count > 1 {
            single * bar_count as f64 + BAR_GROUP_GAP * (bar_count as f64 - 1.0)
        } else {
            single
        };
        let mut b_idx = 0usize;
        for (series_idx, s) in chart.series.iter().enumerate() {
            if s.type_ != SeriesType::Bar {
                continue;
            }
            for (i, &value) in s.data.iter().enumerate() {
                let cy = cat_scale(i);
                let group_top = cy - group_h / 2.0;
                let by = group_top + b_idx as f64 * (single + BAR_GROUP_GAP);
                let val_x = value_scale(js_max_pair(value, y_min));
                let base_x = value_scale(js_max_pair(0.0, y_min));
                bars.push(PositionedBar {
                    x: base_x.min(val_x),
                    y: by,
                    width: (val_x - base_x).abs(),
                    height: single,
                    value,
                    label: cat_labels.get(i).cloned(),
                    series_index: b_idx,
                    color_index: color_map[series_idx],
                });
            }
            b_idx += 1;
        }
    }

    let mut lines: Vec<PositionedLine> = Vec::new();
    let mut line_idx = 0usize;
    for (series_idx, s) in chart.series.iter().enumerate() {
        if s.type_ != SeriesType::Line {
            continue;
        }
        let points = s
            .data
            .iter()
            .enumerate()
            .map(|(i, &v)| LinePoint {
                x: value_scale(v),
                y: cat_scale(i),
                value: v,
                label: cat_labels.get(i).cloned(),
            })
            .collect();
        lines.push(PositionedLine {
            points,
            series_index: line_idx,
            color_index: color_map[series_idx],
        });
        line_idx += 1;
    }

    let x_axis = PositionedAxis {
        ticks: x_ticks,
        line: (left, top + plot_h, left + plot_w, top + plot_h),
        title: has_y_title.then(|| AxisTitle {
            text: chart.y_axis.title.clone().unwrap_or_default(),
            x: left + plot_w / 2.0,
            y: total_h - PADDING,
            rotate: None,
        }),
    };
    let y_axis = PositionedAxis {
        ticks: y_ticks,
        line: (left, top, left, top + plot_h),
        title: has_x_title.then(|| AxisTitle {
            text: chart.x_axis.title.clone().unwrap_or_default(),
            x: PADDING + 4.0,
            y: top + plot_h / 2.0,
            rotate: Some(-90.0),
        }),
    };
    let title = has_title.then(|| PositionedTitle {
        text: chart.title.clone().unwrap_or_default(),
        x: total_w / 2.0,
        y: PADDING + TITLE_FONT_SIZE,
    });
    let legend_y = PADDING + if has_title { TITLE_HEIGHT } else { 0.0 } + LEGEND_HEIGHT / 2.0;
    let legend = if has_legend {
        build_legend_items(chart, total_w / 2.0, legend_y, &color_map)
    } else {
        Vec::new()
    };

    PositionedXyChart {
        width: total_w,
        height: total_h,
        horizontal: true,
        title,
        x_axis,
        y_axis,
        plot_area,
        bars,
        lines,
        grid_lines,
        legend,
    }
}

/// `Math.max(a, b)`: NaN if either is NaN.
fn js_max_pair(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn get_data_count(chart: &XyChart) -> usize {
    if let Some(c) = &chart.x_axis.categories {
        return c.len();
    }
    for s in &chart.series {
        if !s.data.is_empty() {
            return s.data.len();
        }
    }
    1
}

fn get_category_labels(chart: &XyChart, count: usize) -> Vec<String> {
    if let Some(c) = &chart.x_axis.categories {
        return c.clone();
    }
    if let Some((min, max)) = chart.x_axis.range {
        let step = if count > 1 {
            (max - min) / (count as f64 - 1.0)
        } else {
            0.0
        };
        return (0..count)
            .map(|i| format_tick_value(min + step * i as f64))
            .collect();
    }
    (0..count).map(|i| (i + 1).to_string()).collect()
}

fn build_x_ticks(chart: &XyChart, x_scale: &dyn Fn(usize) -> f64, axis_y: f64) -> Vec<AxisTick> {
    let count = get_data_count(chart);
    get_category_labels(chart, count)
        .into_iter()
        .enumerate()
        .map(|(i, label)| AxisTick {
            label,
            x: x_scale(i),
            y: axis_y,
            tx: x_scale(i),
            ty: axis_y + TICK_LENGTH,
            label_x: x_scale(i),
            label_y: axis_y + 18.0,
            text_anchor: TextAnchor::Middle,
        })
        .collect()
}

fn layout_bars(
    chart: &XyChart,
    x_scale: &dyn Fn(usize) -> f64,
    y_scale: &dyn Fn(f64) -> f64,
    band_width: f64,
    y_min: f64,
    cat_labels: &[String],
    color_map: &[usize],
) -> Vec<PositionedBar> {
    let bar_count = chart
        .series
        .iter()
        .filter(|s| s.type_ == SeriesType::Bar)
        .count();
    if bar_count == 0 {
        return Vec::new();
    }
    let usable = band_width * (1.0 - BAR_PAD_RATIO);
    let raw = if bar_count > 1 {
        (usable - (bar_count as f64 - 1.0) * BAR_GROUP_GAP) / bar_count as f64
    } else {
        usable
    };
    let single = raw.min(MAX_BAR_WIDTH);
    let group_w = if bar_count > 1 {
        single * bar_count as f64 + BAR_GROUP_GAP * (bar_count as f64 - 1.0)
    } else {
        single
    };
    let mut bars = Vec::new();
    let mut b_idx = 0usize;
    for (series_idx, s) in chart.series.iter().enumerate() {
        if s.type_ != SeriesType::Bar {
            continue;
        }
        for (i, &value) in s.data.iter().enumerate() {
            let cx = x_scale(i);
            let group_left = cx - group_w / 2.0;
            let bx = group_left + b_idx as f64 * (single + BAR_GROUP_GAP);
            let val_y = y_scale(value);
            let base_y = y_scale(js_max_pair(0.0, y_min));
            bars.push(PositionedBar {
                x: bx,
                y: val_y.min(base_y),
                width: single,
                height: (base_y - val_y).abs(),
                value,
                label: cat_labels.get(i).cloned(),
                series_index: b_idx,
                color_index: color_map[series_idx],
            });
        }
        b_idx += 1;
    }
    bars
}

fn layout_lines(
    chart: &XyChart,
    x_scale: &dyn Fn(usize) -> f64,
    y_scale: &dyn Fn(f64) -> f64,
    cat_labels: &[String],
    color_map: &[usize],
) -> Vec<PositionedLine> {
    let mut lines = Vec::new();
    let mut line_idx = 0usize;
    for (series_idx, s) in chart.series.iter().enumerate() {
        if s.type_ != SeriesType::Line {
            continue;
        }
        let points = s
            .data
            .iter()
            .enumerate()
            .map(|(i, &v)| LinePoint {
                x: x_scale(i),
                y: y_scale(v),
                value: v,
                label: cat_labels.get(i).cloned(),
            })
            .collect();
        lines.push(PositionedLine {
            points,
            series_index: line_idx,
            color_index: color_map[series_idx],
        });
        line_idx += 1;
    }
    lines
}

/// `niceTickValues`.
fn nice_tick_values(min: f64, max: f64) -> Vec<f64> {
    let range = max - min;
    if range <= 0.0 || range.is_nan() {
        // `range <= 0` is false for NaN, and the loop below then never runs.
        if range.is_nan() {
            return Vec::new();
        }
        return vec![min];
    }
    let raw_interval = range / 6.0;
    let magnitude = 10f64.powf(raw_interval.log10().floor());
    let residual = raw_interval / magnitude;
    let nice = if residual <= 1.5 {
        magnitude
    } else if residual <= 3.0 {
        2.0 * magnitude
    } else if residual <= 7.0 {
        5.0 * magnitude
    } else {
        10.0 * magnitude
    };
    let start = (min / nice).ceil() * nice;
    let mut ticks = Vec::new();
    let mut v = start;
    while v <= max + nice * 0.001 {
        ticks.push(puzzle_dsl_core::js_round(v * 1e10) / 1e10);
        v += nice;
    }
    ticks
}

/// `formatTickValue`.
pub(super) fn format_tick_value(v: f64) -> String {
    if v.is_finite() && v == v.trunc() {
        return js_number(v);
    }
    to_fixed(v, u32::from(v.abs() < 10.0))
}

fn build_legend_items(
    chart: &XyChart,
    center_x: f64,
    y: f64,
    color_map: &[usize],
) -> Vec<LegendItem> {
    let mut items: Vec<LegendItem> = Vec::new();
    let (mut bar_idx, mut line_idx) = (0usize, 0usize);
    for (si, s) in chart.series.iter().enumerate() {
        let label = if s.type_ == SeriesType::Bar {
            format!("Bar {}", bar_idx + 1)
        } else {
            format!("Line {}", line_idx + 1)
        };
        items.push(LegendItem {
            label,
            x: 0.0,
            y,
            type_: s.type_,
            series_index: if s.type_ == SeriesType::Bar {
                bar_idx
            } else {
                line_idx
            },
            color_index: color_map[si],
        });
        if s.type_ == SeriesType::Bar {
            bar_idx += 1;
        } else {
            line_idx += 1;
        }
    }
    let widths: Vec<f64> = items
        .iter()
        .map(|item| {
            LEGEND_SWATCH_W
                + LEGEND_GAP
                + measure_text_width(&item.label, LEGEND_FONT_SIZE, LEGEND_FONT_WEIGHT)
        })
        .collect();
    let total_width: f64 =
        widths.iter().fold(0.0, |a, b| a + b) + (items.len() as f64 - 1.0) * LEGEND_ITEM_GAP;
    let mut x = center_x - total_width / 2.0;
    for (i, item) in items.iter_mut().enumerate() {
        item.x = x;
        x += widths[i] + LEGEND_ITEM_GAP;
    }
    items
}
