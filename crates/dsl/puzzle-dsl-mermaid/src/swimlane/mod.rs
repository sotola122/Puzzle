// Ported from sotola122/beautiful-mermaid src/swimlane/ (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! Swimlane diagrams: lanes as ELK partitions, ports on fixed node faces, and an orthogonal
//! router of their own that takes ELK's sections when they are clean.

mod layout;
mod parser;
mod render;
mod routing;
mod types;

pub use layout::{SwimlaneOptions, elk_inputs, layout_swimlane};
pub use parser::parse_swimlane;
pub use render::render_swimlane_svg;
pub use types::*;

use crate::geometry::Guard;

/// Feeds the numbers of a layout to the geometry guard, in the order of the original.
pub fn geometry(l: &SwimlaneLayout, guard: &mut Guard) {
    guard.num("width", l.width);
    guard.num("height", l.height);
    let rect = |guard: &mut Guard, path: &str, b: &Rect| {
        for (k, v) in [
            ("x", b.x),
            ("y", b.y),
            ("width", b.width),
            ("height", b.height),
        ] {
            guard.num(&format!("{path}.{k}"), v);
        }
    };
    for (i, lane) in l.lanes.iter().enumerate() {
        rect(guard, &format!("lanes[{i}].box"), &lane.box_);
        rect(guard, &format!("lanes[{i}].headerBox"), &lane.header_box);
    }
    for (i, n) in l.nodes.iter().enumerate() {
        rect(guard, &format!("nodes[{i}].box"), &n.box_);
    }
    for (i, e) in l.edges.iter().enumerate() {
        for (j, p) in e.points.iter().enumerate() {
            guard.num(&format!("edges[{i}].points[{j}].x"), p.x);
            guard.num(&format!("edges[{i}].points[{j}].y"), p.y);
        }
        if let Some(b) = &e.label_box {
            rect(guard, &format!("edges[{i}].labelBox"), b);
        }
    }
    guard.num("reroutedEdges", l.rerouted_edges as f64);
    if let Some(o) = l.overlapping_edges {
        guard.num("overlappingEdges", o as f64);
    }
}
