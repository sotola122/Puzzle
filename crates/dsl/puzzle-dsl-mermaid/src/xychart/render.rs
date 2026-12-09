// Ported from sotola122/beautiful-mermaid src/xychart/renderer.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use indexmap::IndexMap;
use puzzle_dsl_core::{Color, js_number, js_round, round_to, to_fixed};
use std::fmt::Write as _;

use super::colors::{CHART_ACCENT_FALLBACK, get_series_color};
use super::types::{LegendItem, LinePoint, PositionedXyChart, SeriesType};
use crate::RenderStyle;
use crate::text::measure_text_width;
use crate::theme::{style_block, svg_open_tag};

const TITLE_SIZE: f64 = 18.0;
const TITLE_WEIGHT: f64 = 600.0;
const AXIS_TITLE_SIZE: f64 = 15.0;
const AXIS_TITLE_WEIGHT: f64 = 500.0;
const LABEL_SIZE: f64 = 14.0;
const LABEL_WEIGHT: f64 = 400.0;
const LEGEND_SIZE: f64 = 14.0;
const LEGEND_WEIGHT: f64 = 400.0;
const DOT_RADIUS: f64 = 5.0;
const LINE_WIDTH: f64 = 2.5;
const BAR_RADIUS: f64 = 8.0;

const TIP_FONT_SIZE: f64 = 15.0;
const TIP_FONT_WEIGHT: f64 = 500.0;
const TIP_HEIGHT: f64 = 32.0;
const TIP_PAD_X: f64 = 14.0;
const TIP_OFFSET_Y: f64 = 12.0;
const TIP_RX: f64 = 8.0;
const TIP_MIN_Y: f64 = 4.0;
const TIP_POINTER: f64 = 6.0;

fn n(x: f64) -> String {
    js_number(x)
}

/// `r`: one decimal.
fn r(x: f64) -> String {
    js_number(round_to(x, 1))
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `renderXYChartSvg`. The CSS of the chart is written with resolved `#rrggbb` colours.
pub fn render_xychart_svg(chart: &PositionedXyChart, style: &RenderStyle) -> String {
    let theme = &style.theme;
    let interactive = style.interactive;
    let mut parts: Vec<String> = Vec::new();

    let max_color_idx = chart
        .bars
        .iter()
        .map(|b| b.color_index)
        .chain(chart.lines.iter().map(|l| l.color_index))
        .max()
        .unwrap_or(0);
    let svg_tag = svg_open_tag(&n(chart.width), &n(chart.height), theme, style.transparent)
        .replacen(
            "<svg ",
            &format!("<svg data-xychart-colors=\"{max_color_idx}\" "),
            1,
        );
    parts.push(svg_tag);
    parts.push(style_block(&style.font, None));

    let max_line_points = chart
        .lines
        .iter()
        .map(|l| l.points.len())
        .max()
        .unwrap_or(0);
    let sparse = max_line_points > 0 && max_line_points <= 12;

    parts.push(chart_styles(
        chart,
        interactive,
        theme.accent,
        theme.bg,
        theme,
    ));

    // 1. dot grid
    let plot = chart.plot_area;
    let x_ticks: Vec<f64> = chart.x_axis.ticks.iter().map(|t| t.x).collect();
    let y_vals: Vec<f64> = if chart.horizontal {
        chart.y_axis.ticks.iter().map(|t| t.y).collect()
    } else {
        chart.grid_lines.iter().map(|g| g.y1).collect()
    };
    let x_base = if x_ticks.len() > 1 {
        (x_ticks[1] - x_ticks[0]).abs()
    } else {
        plot.width / 6.0
    };
    let y_base = if y_vals.len() > 1 {
        (y_vals[1] - y_vals[0]).abs()
    } else {
        plot.height / 6.0
    };
    let x_gap = x_base / 1.0f64.max(js_round(x_base / 20.0));
    let y_gap = y_base / 1.0f64.max(js_round(y_base / 20.0));
    let x_anchor = x_ticks.first().copied().unwrap_or(plot.x);
    let y_anchor = y_vals.first().copied().unwrap_or(plot.y);
    let x_start = x_anchor - ((x_anchor - plot.x) / x_gap).ceil() * x_gap;
    let y_start = y_anchor - ((y_anchor - plot.y) / y_gap).ceil() * y_gap;
    let mut y = y_start;
    while y <= plot.y + plot.height + 0.5 {
        let mut x = x_start;
        while x <= plot.x + plot.width + 0.5 {
            parts.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"1.5\" class=\"xychart-grid\"/>",
                r(x),
                r(y)
            ));
            x += x_gap;
        }
        y += y_gap;
    }

    // 2. bars
    let mut bar_overlay: Vec<String> = Vec::new();
    for bar in &chart.bars {
        let label_attr = bar
            .label
            .as_deref()
            .filter(|l| !l.is_empty())
            .map_or(String::new(), |l| format!(" data-label=\"{}\"", esc(l)));
        let data_attrs = format!(" data-value=\"{}\"{label_attr}", n(bar.value));
        let path = if chart.horizontal {
            rounded_right_bar_path(bar.x, bar.y, bar.width, bar.height, BAR_RADIUS)
        } else {
            rounded_top_bar_path(bar.x, bar.y, bar.width, bar.height, BAR_RADIUS)
        };
        parts.push(format!(
            "<path d=\"{path}\" class=\"xychart-bar xychart-color-{}\"{data_attrs}/>",
            bar.color_index
        ));
        if interactive {
            let tip_text = format_tip_value(bar.value);
            let tip_title = match bar.label.as_deref().filter(|l| !l.is_empty()) {
                Some(l) => format!("{l}: {tip_text}"),
                None => tip_text.clone(),
            };
            let tip = tooltip_above(bar.x + bar.width / 2.0, bar.y, &tip_text);
            bar_overlay.push(format!(
                "<g class=\"xychart-bar-group\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\"/><title>{}</title>{tip}</g>",
                r(bar.x), r(bar.y), r(bar.width), r(bar.height), esc(&tip_title)
            ));
        }
    }

    // 3. lines
    for line in &chart.lines {
        if line.points.is_empty() {
            continue;
        }
        let d = smooth_curve_path(&line.points);
        parts.push(format!(
            "<path d=\"{d}\" class=\"xychart-line-shadow xychart-color-{}\" transform=\"translate(0,2)\"/>",
            line.color_index
        ));
        parts.push(format!(
            "<path d=\"{d}\" class=\"xychart-line xychart-color-{}\"/>",
            line.color_index
        ));
    }

    // 4. dots
    let mut dot_overlay: Vec<String> = Vec::new();
    if interactive || sparse {
        struct Dot {
            x: f64,
            y: f64,
            value: f64,
            label: Option<String>,
            series_index: usize,
            color_index: usize,
        }

        let mut line_legend: IndexMap<usize, String> = IndexMap::new();
        for item in &chart.legend {
            if item.type_ == SeriesType::Line {
                line_legend.insert(item.series_index, item.label.clone());
            }
        }
        let mut columns: IndexMap<String, Vec<Dot>> = IndexMap::new();
        for line in &chart.lines {
            for p in &line.points {
                columns.entry(r(p.x)).or_default().push(Dot {
                    x: p.x,
                    y: p.y,
                    value: p.value,
                    label: p.label.clone(),
                    series_index: line.series_index,
                    color_index: line.color_index,
                });
            }
        }
        let data_attrs = |e: &Dot| {
            let label = e
                .label
                .as_deref()
                .filter(|l| !l.is_empty())
                .map_or(String::new(), |l| format!(" data-label=\"{}\"", esc(l)));
            format!(" data-value=\"{}\"{label}", n(e.value))
        };
        for entries in columns.values() {
            let cx = entries[0].x;
            let label = entries[0].label.clone().unwrap_or_default();

            if interactive && entries.len() > 1 {
                let top_y = entries.iter().map(|e| e.y).fold(f64::INFINITY, f64::min);
                let bot_y = entries
                    .iter()
                    .map(|e| e.y)
                    .fold(f64::NEG_INFINITY, f64::max);
                let hit_pad = DOT_RADIUS * 3.0;
                let hit_area = format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\" class=\"xychart-hit\"/>",
                    r(cx - hit_pad),
                    r(top_y - hit_pad),
                    r(hit_pad * 2.0),
                    r(bot_y - top_y + hit_pad * 2.0)
                );
                let tip_entries: Vec<(String, String)> = entries
                    .iter()
                    .map(|e| {
                        (
                            format_tip_value(e.value),
                            line_legend
                                .get(&e.series_index)
                                .filter(|l| !l.is_empty())
                                .cloned()
                                .unwrap_or_else(|| format!("Line {}", e.series_index + 1)),
                        )
                    })
                    .collect();
                let tip = multi_tooltip_above(cx, top_y - DOT_RADIUS, &label, &tip_entries);
                let val_strs: Vec<&str> = tip_entries.iter().map(|e| e.0.as_str()).collect();
                let joined = val_strs.join(" \u{b7} ");
                let title_text = if label.is_empty() {
                    joined
                } else {
                    format!("{label}: {joined}")
                };

                let mut group = format!("<g class=\"xychart-dot-group\">{hit_area}");
                for e in entries {
                    let _ = write!(
                        group,
                        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"xychart-dot xychart-color-{}\"{}/>",
                        r(e.x),
                        r(e.y),
                        n(DOT_RADIUS),
                        e.color_index,
                        data_attrs(e)
                    );
                }
                let _ = write!(group, "<title>{}</title>{tip}</g>", esc(&title_text));
                dot_overlay.push(group);
            } else if interactive {
                let e = &entries[0];
                let tip_text = format_tip_value(e.value);
                let tip_title = match e.label.as_deref().filter(|l| !l.is_empty()) {
                    Some(l) => format!("{l}: {tip_text}"),
                    None => tip_text.clone(),
                };
                let tip = tooltip_above(cx, e.y - DOT_RADIUS, &tip_text);
                let hit_area = if sparse {
                    format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"transparent\" class=\"xychart-hit\"/>",
                        r(cx),
                        r(e.y),
                        n(DOT_RADIUS * 3.0)
                    )
                } else {
                    String::new()
                };
                dot_overlay.push(format!(
                    "<g class=\"xychart-dot-group\">{hit_area}<circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"xychart-dot xychart-color-{}\"{}/><title>{}</title>{tip}</g>",
                    r(e.x), r(e.y), n(DOT_RADIUS), e.color_index, data_attrs(e), esc(&tip_title)
                ));
            } else {
                for e in entries {
                    parts.push(format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"xychart-dot xychart-color-{}\"{}/>",
                        r(e.x), r(e.y), n(DOT_RADIUS), e.color_index, data_attrs(e)
                    ));
                }
            }
        }
    }

    // 5. axis labels
    for tick in chart.x_axis.ticks.iter().chain(chart.y_axis.ticks.iter()) {
        parts.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-label\">{}</text>",
            n(tick.label_x), n(tick.label_y), tick.text_anchor.as_str(), n(LABEL_SIZE), n(LABEL_WEIGHT), esc(&tick.label)
        ));
    }

    // 6. axis titles
    for axis in [&chart.x_axis, &chart.y_axis] {
        if let Some(t) = &axis.title {
            let transform = match t.rotate {
                Some(rot) if rot != 0.0 => {
                    format!(" transform=\"rotate({},{},{})\"", n(rot), n(t.x), n(t.y))
                }
                _ => String::new(),
            };
            parts.push(format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\"{transform} font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-axis-title\">{}</text>",
                n(t.x), n(t.y), n(AXIS_TITLE_SIZE), n(AXIS_TITLE_WEIGHT), esc(&t.text)
            ));
        }
    }

    // 7. title
    if let Some(t) = &chart.title {
        parts.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-title\">{}</text>",
            n(t.x), n(t.y), n(TITLE_SIZE), n(TITLE_WEIGHT), esc(&t.text)
        ));
    }

    // 8. legend
    for item in &chart.legend {
        parts.push(legend_item(item));
    }

    // 9. overlay
    parts.extend(bar_overlay);
    parts.extend(dot_overlay);
    parts.push("</svg>".to_owned());
    parts.join("\n")
}

fn legend_item(item: &LegendItem) -> String {
    let (sw, sh, gap) = (14.0, 14.0, 6.0);
    let mut out = String::new();
    if item.type_ == SeriesType::Bar {
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" class=\"xychart-bar xychart-color-{}\"/>",
            n(item.x),
            n(item.y - sh / 2.0),
            n(sw),
            n(sh),
            item.color_index
        );
    } else {
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" class=\"xychart-legend-line xychart-color-{}\"/>",
            n(item.x),
            n(item.y),
            n(item.x + sw),
            n(item.y),
            n(LINE_WIDTH),
            item.color_index
        );
    }
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"start\" font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-label\">{}</text>",
        n(item.x + sw + gap),
        n(item.y),
        n(LEGEND_SIZE),
        n(LEGEND_WEIGHT),
        esc(&item.label)
    );
    out
}

/// `chartStyles`: the `<style>` of the chart, with colours resolved to hex.
fn chart_styles(
    chart: &PositionedXyChart,
    interactive: bool,
    accent: Option<Color>,
    bg: Color,
    theme: &crate::theme::Theme,
) -> String {
    let accent_hex = accent.unwrap_or(CHART_ACCENT_FALLBACK);
    let mut indices: Vec<usize> = chart
        .bars
        .iter()
        .map(|b| b.color_index)
        .chain(chart.lines.iter().map(|l| l.color_index))
        .collect();
    indices.sort_unstable();
    indices.dedup();

    let mut rules: Vec<String> = Vec::new();
    for &idx in &indices {
        let color = if idx == 0 {
            accent.unwrap_or(CHART_ACCENT_FALLBACK)
        } else {
            get_series_color(idx, accent_hex, Some(bg))
        };
        let fill = bg.mix_percent(color, 75.0);
        rules.push(format!(
            "  .xychart-bar.xychart-color-{idx} {{ stroke: {color}; fill: {fill}; }}"
        ));
        rules.push(format!(
            "  path.xychart-color-{idx}, line.xychart-color-{idx} {{ stroke: {color}; }}"
        ));
        rules.push(format!("  circle.xychart-color-{idx} {{ fill: {color}; }}"));
    }

    let tip_rules = if interactive {
        format!(
            "\n  .xychart-tip {{ opacity: 0; pointer-events: none; }}\n  .xychart-tip-bg {{ fill: {text}; }}\n  .xychart-tip-text {{ fill: {bg}; font-size: {}px; font-weight: {}; }}\n  .xychart-tip-ptr {{ fill: {text}; }}\n  .xychart-bar-group:hover .xychart-tip,\n  .xychart-dot-group:hover .xychart-tip {{ opacity: 1; }}",
            n(TIP_FONT_SIZE),
            n(TIP_FONT_WEIGHT),
            text = theme.text
        )
    } else {
        String::new()
    };

    format!(
        "<style>\n  .xychart-grid {{ fill: {}; stroke: none; opacity: 0.65; }}\n  .xychart-bar {{ stroke-width: 1.5; }}\n  .xychart-line {{ fill: none; stroke-width: {}; stroke-linecap: round; stroke-linejoin: round; }}\n  .xychart-line-shadow {{ fill: none; stroke-width: 5; stroke-linecap: round; stroke-linejoin: round; opacity: 0.12; }}\n  .xychart-dot {{ stroke: {bg}; stroke-width: 2; }}\n  .xychart-label {{ fill: {}; }}\n  .xychart-axis-title {{ fill: {}; }}\n  .xychart-title {{ fill: {}; }}\n{}{tip_rules}\n</style>",
        theme.inner_stroke,
        n(LINE_WIDTH),
        theme.text_muted,
        theme.text_sec,
        theme.text,
        rules.join("\n")
    )
}

fn rounded_top_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    let rr = radius.min(w / 2.0).min(h / 2.0);
    if rr <= 0.0 {
        return format!("M{},{} h{} v{} h{} Z", r(x), r(y), r(w), r(h), r(-w));
    }
    [
        format!("M{},{}", r(x), r(y + rr)),
        format!("Q{},{} {},{}", r(x), r(y), r(x + rr), r(y)),
        format!("L{},{}", r(x + w - rr), r(y)),
        format!("Q{},{} {},{}", r(x + w), r(y), r(x + w), r(y + rr)),
        format!("L{},{}", r(x + w), r(y + h - rr)),
        format!("Q{},{} {},{}", r(x + w), r(y + h), r(x + w - rr), r(y + h)),
        format!("L{},{}", r(x + rr), r(y + h)),
        format!("Q{},{} {},{}", r(x), r(y + h), r(x), r(y + h - rr)),
        "Z".to_owned(),
    ]
    .join(" ")
}

fn rounded_right_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    let rr = radius.min(w / 2.0).min(h / 2.0);
    if rr <= 0.0 {
        return format!("M{},{} h{} v{} h{} Z", r(x), r(y), r(w), r(h), r(-w));
    }
    [
        format!("M{},{}", r(x + rr), r(y)),
        format!("L{},{}", r(x + w - rr), r(y)),
        format!("Q{},{} {},{}", r(x + w), r(y), r(x + w), r(y + rr)),
        format!("L{},{}", r(x + w), r(y + h - rr)),
        format!("Q{},{} {},{}", r(x + w), r(y + h), r(x + w - rr), r(y + h)),
        format!("L{},{}", r(x + rr), r(y + h)),
        format!("Q{},{} {},{}", r(x), r(y + h), r(x), r(y + h - rr)),
        format!("L{},{}", r(x), r(y + rr)),
        format!("Q{},{} {},{}", r(x), r(y), r(x + rr), r(y)),
        "Z".to_owned(),
    ]
    .join(" ")
}

/// Natural cubic spline through the points, as SVG cubic Béziers.
fn smooth_curve_path(points: &[LinePoint]) -> String {
    if points.is_empty() {
        return String::new();
    }
    if points.len() == 1 {
        return format!("M{},{}", r(points[0].x), r(points[0].y));
    }
    if points.len() == 2 {
        return format!(
            "M{},{} L{},{}",
            r(points[0].x),
            r(points[0].y),
            r(points[1].x),
            r(points[1].y)
        );
    }
    let n_pts = points.len();
    let mut h: Vec<f64> = Vec::new();
    let mut delta: Vec<f64> = Vec::new();
    for i in 0..n_pts - 1 {
        h.push(points[i + 1].x - points[i].x);
        delta.push(if h[i] == 0.0 {
            0.0
        } else {
            (points[i + 1].y - points[i].y) / h[i]
        });
    }

    let mut c = vec![0.0f64; n_pts];
    if n_pts > 2 {
        let mut cp = vec![0.0f64; n_pts];
        let mut dp = vec![0.0f64; n_pts];
        for i in 1..n_pts - 1 {
            let diag = 2.0 * (h[i - 1] + h[i]);
            let rhs = 3.0 * (delta[i] - delta[i - 1]);
            if i == 1 {
                cp[i] = h[i] / diag;
                dp[i] = rhs / diag;
            } else {
                let w = diag - h[i - 1] * cp[i - 1];
                cp[i] = h[i] / w;
                dp[i] = (rhs - h[i - 1] * dp[i - 1]) / w;
            }
        }
        for i in (1..=n_pts - 2).rev() {
            c[i] = dp[i] - cp[i] * c[i + 1];
        }
    }

    let mut slopes = vec![0.0f64; n_pts];
    for i in 0..n_pts - 1 {
        slopes[i] = delta[i] - h[i] * (2.0 * c[i] + c[i + 1]) / 3.0;
    }
    slopes[n_pts - 1] = delta[n_pts - 2] + h[n_pts - 2] * c[n_pts - 2] / 3.0;

    let mut path = format!("M{},{}", r(points[0].x), r(points[0].y));
    for i in 0..n_pts - 1 {
        let seg = h[i] / 3.0;
        let cp1x = points[i].x + seg;
        let cp1y = points[i].y + slopes[i] * seg;
        let cp2x = points[i + 1].x - seg;
        let cp2y = points[i + 1].y - slopes[i + 1] * seg;
        let _ = write!(
            path,
            " C{},{} {},{} {},{}",
            r(cp1x),
            r(cp1y),
            r(cp2x),
            r(cp2y),
            r(points[i + 1].x),
            r(points[i + 1].y)
        );
    }
    path
}

fn multi_tooltip_above(cx: f64, top_y: f64, label: &str, entries: &[(String, String)]) -> String {
    let line_h = 20.0;
    let pad_y = 6.0;
    let label_gap = 10.0;
    let heading_w = measure_text_width(label, TIP_FONT_SIZE, 600.0);
    let max_row_w = entries
        .iter()
        .map(|(text, legend)| {
            measure_text_width(legend, TIP_FONT_SIZE, TIP_FONT_WEIGHT)
                + label_gap
                + measure_text_width(text, TIP_FONT_SIZE, TIP_FONT_WEIGHT)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let bg_w = heading_w.max(max_row_w) + TIP_PAD_X * 2.0;
    let bg_h = pad_y + line_h + entries.len() as f64 * line_h + pad_y;
    let tip_y = TIP_MIN_Y.max(top_y - TIP_OFFSET_Y - bg_h - TIP_POINTER);
    let bg_x = cx - bg_w / 2.0;
    let ptr_x = cx;
    let ptr_y = tip_y + bg_h;
    let ps = TIP_POINTER;
    let pointer = format!(
        "<polygon points=\"{},{} {},{} {},{}\" class=\"xychart-tip xychart-tip-ptr\"/>",
        r(ptr_x - ps),
        r(ptr_y),
        r(ptr_x + ps),
        r(ptr_y),
        r(ptr_x),
        r(ptr_y + ps)
    );
    let mut svg = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" class=\"xychart-tip xychart-tip-bg\"/>",
        r(bg_x),
        r(tip_y),
        r(bg_w),
        n(bg_h),
        n(TIP_RX)
    );
    svg.push_str(&pointer);
    let mut text_y = tip_y + pad_y + line_h / 2.0;
    let _ = write!(
        svg,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-weight=\"600\" font-size=\"{}\" dy=\"0.35em\" class=\"xychart-tip xychart-tip-text\">{}</text>",
        r(cx),
        r(text_y),
        n(TIP_FONT_SIZE),
        esc(label)
    );
    let row_left = bg_x + TIP_PAD_X;
    let row_right = bg_x + bg_w - TIP_PAD_X;
    for (text, legend) in entries {
        text_y += line_h;
        let _ = write!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"start\" font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-tip xychart-tip-text\">{}</text>",
            r(row_left),
            r(text_y),
            n(TIP_FONT_SIZE),
            n(TIP_FONT_WEIGHT),
            esc(legend)
        );
        let _ = write!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-size=\"{}\" font-weight=\"{}\" dy=\"0.35em\" class=\"xychart-tip xychart-tip-text\">{}</text>",
            r(row_right),
            r(text_y),
            n(TIP_FONT_SIZE),
            n(TIP_FONT_WEIGHT),
            esc(text)
        );
    }
    svg
}

fn tooltip_above(cx: f64, top_y: f64, text: &str) -> String {
    let text_w = measure_text_width(text, TIP_FONT_SIZE, TIP_FONT_WEIGHT);
    let bg_w = text_w + TIP_PAD_X * 2.0;
    let bg_h = TIP_HEIGHT;
    let tip_y = TIP_MIN_Y.max(top_y - TIP_OFFSET_Y - bg_h - TIP_POINTER);
    let bg_x = cx - bg_w / 2.0;
    let text_y = tip_y + bg_h / 2.0;
    let ptr_y = tip_y + bg_h;
    let ps = TIP_POINTER;
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" class=\"xychart-tip xychart-tip-bg\"/><polygon points=\"{},{} {},{} {},{}\" class=\"xychart-tip xychart-tip-ptr\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dy=\"0.35em\" class=\"xychart-tip xychart-tip-text\">{}</text>",
        r(bg_x),
        r(tip_y),
        r(bg_w),
        n(bg_h),
        n(TIP_RX),
        r(cx - ps),
        r(ptr_y),
        r(cx + ps),
        r(ptr_y),
        r(cx),
        r(ptr_y + ps),
        r(cx),
        r(text_y),
        esc(text)
    )
}

/// `formatTipValue`: integers with thousands separators (`toLocaleString('en-US')`).
fn format_tip_value(v: f64) -> String {
    if v.is_finite() && v == v.trunc() {
        if v == 0.0 && v.is_sign_negative() {
            return "-0".to_owned();
        }
        let digits = format!("{:.0}", v.abs());
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        return if v < 0.0 { format!("-{out}") } else { out };
    }
    to_fixed(v, u32::from(v.abs() < 10.0))
}
