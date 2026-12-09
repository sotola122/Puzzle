// Ported from sotola122/beautiful-mermaid src/sequence/{types,parser,layout,renderer}.ts (MIT,
// Copyright (c) 2026 Craft Docs; fork maintained by sotola122).

//! Sequence diagrams: a timeline layout of its own (no ELK).

mod layout;
mod parser;
mod render;
mod types;

pub use layout::layout_sequence;
pub use parser::parse_sequence;
pub use render::render_sequence_svg;
pub use types::*;

use crate::geometry::Guard;

/// Feeds the numbers of a positioned diagram to the geometry guard, in the order of the original.
pub fn geometry(d: &PositionedSequence, guard: &mut Guard) {
    guard.num("width", d.width);
    guard.num("height", d.height);
    for (i, a) in d.actors.iter().enumerate() {
        for (k, v) in [
            ("x", a.x),
            ("y", a.y),
            ("width", a.width),
            ("height", a.height),
        ] {
            guard.num(&format!("actors[{i}].{k}"), v);
        }
    }
    for (i, l) in d.lifelines.iter().enumerate() {
        for (k, v) in [("x", l.x), ("topY", l.top_y), ("bottomY", l.bottom_y)] {
            guard.num(&format!("lifelines[{i}].{k}"), v);
        }
    }
    for (i, m) in d.messages.iter().enumerate() {
        for (k, v) in [("x1", m.x1), ("x2", m.x2), ("y", m.y)] {
            guard.num(&format!("messages[{i}].{k}"), v);
        }
    }
    for (i, a) in d.activations.iter().enumerate() {
        for (k, v) in [
            ("x", a.x),
            ("topY", a.top_y),
            ("bottomY", a.bottom_y),
            ("width", a.width),
        ] {
            guard.num(&format!("activations[{i}].{k}"), v);
        }
    }
    for (i, b) in d.blocks.iter().enumerate() {
        for (k, v) in [
            ("x", b.x),
            ("y", b.y),
            ("width", b.width),
            ("height", b.height),
        ] {
            guard.num(&format!("blocks[{i}].{k}"), v);
        }
        for (j, div) in b.dividers.iter().enumerate() {
            guard.num(&format!("blocks[{i}].dividers[{j}].y"), div.y);
        }
    }
    for (i, n) in d.notes.iter().enumerate() {
        for (k, v) in [
            ("x", n.x),
            ("y", n.y),
            ("width", n.width),
            ("height", n.height),
        ] {
            guard.num(&format!("notes[{i}].{k}"), v);
        }
    }
}
