//! Flowcharts and state diagrams (they share parser, layout and renderer).

pub mod clip;
pub mod layout;
pub mod parser;
pub mod render;
pub mod types;

use crate::geometry::Guard;
use types::PositionedGraph;

/// Feeds the numbers of a positioned graph to the geometry guard, in the order of the original.
pub fn geometry(graph: &PositionedGraph, guard: &mut Guard) {
    fn groups(list: &[types::PositionedGroup], prefix: &str, guard: &mut Guard) {
        for (i, g) in list.iter().enumerate() {
            for (k, v) in [
                ("x", g.x),
                ("y", g.y),
                ("width", g.width),
                ("height", g.height),
            ] {
                guard.num(&format!("{prefix}[{i}].{k}"), v);
            }
            groups(&g.children, &format!("{prefix}[{i}].children"), guard);
        }
    }

    guard.num("width", graph.width);
    guard.num("height", graph.height);
    for (i, n) in graph.nodes.iter().enumerate() {
        for (k, v) in [
            ("x", n.x),
            ("y", n.y),
            ("width", n.width),
            ("height", n.height),
        ] {
            guard.num(&format!("nodes[{i}].{k}"), v);
        }
    }
    for (i, e) in graph.edges.iter().enumerate() {
        for (j, p) in e.points.iter().enumerate() {
            guard.num(&format!("edges[{i}].points[{j}].x"), p.x);
            guard.num(&format!("edges[{i}].points[{j}].y"), p.y);
        }
        if let Some(p) = e.label_position {
            guard.num(&format!("edges[{i}].labelPosition.x"), p.x);
            guard.num(&format!("edges[{i}].labelPosition.y"), p.y);
        }
    }
    groups(&graph.groups, "groups", guard);
}
