// Ported from sotola122/beautiful-mermaid src/xychart/{types,parser,colors,layout,renderer}.ts
// (MIT, Copyright (c) 2026 Craft Docs; fork maintained by sotola122).

//! XY charts (`xychart-beta`): bars and smooth lines on a categorical or numeric axis.
//! No ELK; the layout maps data to pixels directly.

mod colors;
mod layout;
mod parser;
mod render;
mod types;

pub use colors::{CHART_ACCENT_FALLBACK, get_series_color};
pub use layout::layout_xychart;
pub use parser::parse_xychart;
pub use render::render_xychart_svg;
pub use types::*;

use crate::geometry::Guard;

/// Feeds the numbers of a positioned chart to the geometry guard, in the order of the original.
pub fn geometry(c: &PositionedXyChart, guard: &mut Guard) {
    guard.num("width", c.width);
    guard.num("height", c.height);
    if let Some(t) = &c.title {
        guard.num("title.x", t.x);
        guard.num("title.y", t.y);
    }
    for (name, axis) in [("xAxis", &c.x_axis), ("yAxis", &c.y_axis)] {
        if let Some(t) = &axis.title {
            guard.num(&format!("{name}.title.x"), t.x);
            guard.num(&format!("{name}.title.y"), t.y);
            if let Some(r) = t.rotate {
                guard.num(&format!("{name}.title.rotate"), r);
            }
        }
        for (i, tick) in axis.ticks.iter().enumerate() {
            for (k, v) in [
                ("x", tick.x),
                ("y", tick.y),
                ("tx", tick.tx),
                ("ty", tick.ty),
                ("labelX", tick.label_x),
                ("labelY", tick.label_y),
            ] {
                guard.num(&format!("{name}.ticks[{i}].{k}"), v);
            }
        }
        for (k, v) in [
            ("x1", axis.line.0),
            ("y1", axis.line.1),
            ("x2", axis.line.2),
            ("y2", axis.line.3),
        ] {
            guard.num(&format!("{name}.line.{k}"), v);
        }
    }
    for (k, v) in [
        ("x", c.plot_area.x),
        ("y", c.plot_area.y),
        ("width", c.plot_area.width),
        ("height", c.plot_area.height),
    ] {
        guard.num(&format!("plotArea.{k}"), v);
    }
    for (i, b) in c.bars.iter().enumerate() {
        for (k, v) in [
            ("x", b.x),
            ("y", b.y),
            ("width", b.width),
            ("height", b.height),
            ("value", b.value),
        ] {
            guard.num(&format!("bars[{i}].{k}"), v);
        }
    }
    for (i, l) in c.lines.iter().enumerate() {
        for (j, p) in l.points.iter().enumerate() {
            for (k, v) in [("x", p.x), ("y", p.y), ("value", p.value)] {
                guard.num(&format!("lines[{i}].points[{j}].{k}"), v);
            }
        }
    }
    for (i, g) in c.grid_lines.iter().enumerate() {
        for (k, v) in [("x1", g.x1), ("y1", g.y1), ("x2", g.x2), ("y2", g.y2)] {
            guard.num(&format!("gridLines[{i}].{k}"), v);
        }
    }
    for (i, l) in c.legend.iter().enumerate() {
        guard.num(&format!("legend[{i}].x"), l.x);
        guard.num(&format!("legend[{i}].y"), l.y);
    }
}
