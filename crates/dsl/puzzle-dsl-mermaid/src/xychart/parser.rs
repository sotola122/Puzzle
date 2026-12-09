// Ported from sotola122/beautiful-mermaid src/xychart/parser.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use super::types::{SeriesType, XyAxis, XyChart, XySeries};

/// JavaScript's `parseFloat`: the longest numeric prefix, `NaN` when there is none.
pub(crate) fn parse_float(text: &str) -> f64 {
    let t = text.trim_start();
    if let Some(m) = re!(r"^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?").find(t) {
        return m.as_str().parse().unwrap_or(f64::NAN);
    }
    if let Some(rest) = t
        .strip_prefix("Infinity")
        .or_else(|| t.strip_prefix("+Infinity"))
    {
        let _ = rest;
        return f64::INFINITY;
    }
    if t.starts_with("-Infinity") {
        return f64::NEG_INFINITY;
    }
    f64::NAN
}

fn parse_numeric_array(text: &str) -> Vec<f64> {
    text.split(',').map(|s| parse_float(s.trim())).collect()
}

/// `parseXYChart`: `lines` are the trimmed, non-comment lines (the header included).
pub fn parse_xychart(lines: &[String]) -> XyChart {
    let mut x_axis = XyAxis::default();
    let mut y_axis = XyAxis::default();
    let mut series: Vec<XySeries> = Vec::new();
    let mut title: Option<String> = None;
    let mut horizontal = false;

    for line in lines {
        if re!(r"(?i)^xychart(-beta)?\b").is_match(line) {
            if re!(r"(?i)\bhorizontal\b").is_match(line) {
                horizontal = true;
            }
            continue;
        }
        if let Some(c) = re!(r#"^title\s+"([^"]+)""#).captures(line) {
            title = Some(c[1].to_owned());
            continue;
        }
        if let Some(c) = re!(r#"^x-axis\s+(?:"([^"]*)"\s*)?\[([^\]]+)\]"#).captures(line) {
            if let Some(t) = c.get(1).filter(|m| !m.as_str().is_empty()) {
                x_axis.title = Some(t.as_str().to_owned());
            }
            x_axis.categories = Some(c[2].split(',').map(|s| s.trim().to_owned()).collect());
            continue;
        }
        if let Some(c) = re!(
            r#"^x-axis\s+(?:"([^"]*)"\s+)?(-?[0-9]+(?:\.[0-9]+)?)\s*-->\s*(-?[0-9]+(?:\.[0-9]+)?)"#
        )
        .captures(line)
        {
            if let Some(t) = c.get(1).filter(|m| !m.as_str().is_empty()) {
                x_axis.title = Some(t.as_str().to_owned());
            }
            x_axis.range = Some((parse_float(&c[2]), parse_float(&c[3])));
            continue;
        }
        if let Some(c) = re!(
            r#"^y-axis\s+(?:"([^"]*)"\s+)?(-?[0-9]+(?:\.[0-9]+)?)\s*-->\s*(-?[0-9]+(?:\.[0-9]+)?)"#
        )
        .captures(line)
        {
            if let Some(t) = c.get(1).filter(|m| !m.as_str().is_empty()) {
                y_axis.title = Some(t.as_str().to_owned());
            }
            y_axis.range = Some((parse_float(&c[2]), parse_float(&c[3])));
            continue;
        }
        if let Some(c) = re!(r#"^y-axis\s+"([^"]+)"\s*$"#).captures(line) {
            y_axis.title = Some(c[1].to_owned());
            continue;
        }
        if let Some(c) = re!(r"^bar\s+\[([^\]]+)\]").captures(line) {
            series.push(XySeries {
                type_: SeriesType::Bar,
                data: parse_numeric_array(&c[1]),
            });
            continue;
        }
        if let Some(c) = re!(r"^line\s+\[([^\]]+)\]").captures(line) {
            series.push(XySeries {
                type_: SeriesType::Line,
                data: parse_numeric_array(&c[1]),
            });
        }
    }

    if y_axis.range.is_none() && !series.is_empty() {
        let all: Vec<f64> = series.iter().flat_map(|s| s.data.iter().copied()).collect();
        // `Math.min(...values)`: NaN if any value is NaN.
        let mut min = all.iter().copied().fold(f64::INFINITY, |a, b| {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else {
                a.min(b)
            }
        });
        let mut max = all.iter().copied().fold(f64::NEG_INFINITY, |a, b| {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else {
                a.max(b)
            }
        });
        let diff = max - min;
        let span = if diff == 0.0 || diff.is_nan() {
            1.0
        } else {
            diff
        };
        min -= span * 0.1;
        max += span * 0.1;
        if min > 0.0 && min < span * 0.5 {
            min = 0.0;
        }
        y_axis.range = Some((min, max));
    }
    if y_axis.range.is_none() {
        y_axis.range = Some((0.0, 100.0));
    }
    XyChart {
        title,
        horizontal,
        x_axis,
        y_axis,
        series,
    }
}
