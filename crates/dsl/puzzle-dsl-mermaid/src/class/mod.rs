// Ported from sotola122/beautiful-mermaid src/class/{types,parser,layout,renderer}.ts (MIT,
// Copyright (c) 2026 Craft Docs; fork maintained by sotola122).

//! Class diagrams (layout by ELK).

mod layout;
mod parser;
mod render;
mod types;

pub use layout::{class_elk_input, layout_class};
pub use parser::parse_class;
pub use render::render_class_svg;
pub use types::*;

use crate::geometry::Guard;

/// Feeds the numbers of a positioned diagram to the geometry guard, in the order of the original.
pub fn geometry(d: &PositionedClassDiagram, guard: &mut Guard) {
    guard.num("width", d.width);
    guard.num("height", d.height);
    for (i, c) in d.classes.iter().enumerate() {
        for (k, v) in [
            ("x", c.x),
            ("y", c.y),
            ("width", c.width),
            ("height", c.height),
            ("headerHeight", c.header_height),
            ("attrHeight", c.attr_height),
            ("methodHeight", c.method_height),
        ] {
            guard.num(&format!("classes[{i}].{k}"), v);
        }
    }
    for (i, r) in d.relationships.iter().enumerate() {
        for (j, p) in r.points.iter().enumerate() {
            guard.num(&format!("relationships[{i}].points[{j}].x"), p.x);
            guard.num(&format!("relationships[{i}].points[{j}].y"), p.y);
        }
        if let Some(p) = r.label_position {
            guard.num(&format!("relationships[{i}].labelPosition.x"), p.x);
            guard.num(&format!("relationships[{i}].labelPosition.y"), p.y);
        }
    }
}
