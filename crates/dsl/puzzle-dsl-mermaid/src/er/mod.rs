// Ported from sotola122/beautiful-mermaid src/er/{types,parser,layout,renderer}.ts (MIT,
// Copyright (c) 2026 Craft Docs; fork maintained by sotola122).

//! ER diagrams (layout by ELK).

mod layout;
mod parser;
mod render;
mod types;

pub use layout::{er_elk_input, layout_er};
pub use parser::parse_er;
pub use render::render_er_svg;
pub use types::*;

use crate::geometry::Guard;

/// Feeds the numbers of a positioned diagram to the geometry guard, in the order of the original.
pub fn geometry(d: &PositionedErDiagram, guard: &mut Guard) {
    guard.num("width", d.width);
    guard.num("height", d.height);
    for (i, e) in d.entities.iter().enumerate() {
        for (k, v) in [
            ("x", e.x),
            ("y", e.y),
            ("width", e.width),
            ("height", e.height),
            ("headerHeight", e.header_height),
            ("rowHeight", e.row_height),
        ] {
            guard.num(&format!("entities[{i}].{k}"), v);
        }
    }
    for (i, r) in d.relationships.iter().enumerate() {
        for (j, p) in r.points.iter().enumerate() {
            guard.num(&format!("relationships[{i}].points[{j}].x"), p.x);
            guard.num(&format!("relationships[{i}].points[{j}].y"), p.y);
        }
    }
}
