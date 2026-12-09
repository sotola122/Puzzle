// Ported from sotola122/beautiful-mermaid src/class/layout.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use std::collections::HashMap;

use serde_json::{Value, json};

use super::types::{
    ClassDiagram, ClassMember, PositionedClassDiagram, PositionedClassNode,
    PositionedClassRelationship,
};
use crate::graph::types::Point;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, FONT_WEIGHT_NODE_LABEL,
    estimate_mono_text_width, measure_multiline, measure_text_width,
};

pub(super) const PADDING: f64 = 40.0;
pub(super) const BOX_PAD_X: f64 = 8.0;
const HEADER_BASE_HEIGHT: f64 = 32.0;
const ANNOTATION_HEIGHT: f64 = 16.0;
const MEMBER_ROW_HEIGHT: f64 = 20.0;
const SECTION_PAD_Y: f64 = 8.0;
const EMPTY_SECTION_HEIGHT: f64 = 8.0;
const MIN_WIDTH: f64 = 120.0;
const MEMBER_FONT_SIZE: f64 = 11.0;
const NODE_SPACING: f64 = 40.0;
const LAYER_SPACING: f64 = 60.0;

struct Size {
    width: f64,
    height: f64,
    header_height: f64,
    attr_height: f64,
    method_height: f64,
}

/// `memberToString`.
pub fn member_to_string(m: &ClassMember) -> String {
    let vis = if m.visibility.is_empty() {
        String::new()
    } else {
        format!("{} ", m.visibility)
    };
    let name = if m.is_method {
        format!("{}({})", m.name, m.params.as_deref().unwrap_or(""))
    } else {
        m.name.clone()
    };
    let type_ = m
        .type_
        .as_deref()
        .map_or(String::new(), |t| format!(": {t}"));
    format!("{vis}{name}{type_}")
}

fn max_member_width(members: &[ClassMember]) -> f64 {
    let mut max_w = 0.0;
    for m in members {
        let w = estimate_mono_text_width(&member_to_string(m), MEMBER_FONT_SIZE);
        if w > max_w {
            max_w = w;
        }
    }
    max_w
}

/// The ELK graph of a class diagram, with the box sizes.
fn build_elk_graph(diagram: &ClassDiagram) -> (Value, HashMap<String, Size>) {
    let mut sizes: HashMap<String, Size> = HashMap::new();
    for cls in &diagram.classes {
        let header_height = if cls.annotation.is_some() {
            HEADER_BASE_HEIGHT + ANNOTATION_HEIGHT
        } else {
            HEADER_BASE_HEIGHT
        };
        let attr_height = if cls.attributes.is_empty() {
            EMPTY_SECTION_HEIGHT
        } else {
            cls.attributes.len() as f64 * MEMBER_ROW_HEIGHT + SECTION_PAD_Y
        };
        let method_height = if cls.methods.is_empty() {
            EMPTY_SECTION_HEIGHT
        } else {
            cls.methods.len() as f64 * MEMBER_ROW_HEIGHT + SECTION_PAD_Y
        };
        let header_text_w =
            measure_text_width(&cls.label, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL);
        let max_attr_w = max_member_width(&cls.attributes);
        let max_method_w = max_member_width(&cls.methods);
        let width = MIN_WIDTH
            .max(header_text_w + BOX_PAD_X * 2.0)
            .max(max_attr_w + BOX_PAD_X * 2.0)
            .max(max_method_w + BOX_PAD_X * 2.0);
        let height = header_height + attr_height + method_height;
        sizes.insert(
            cls.id.clone(),
            Size {
                width,
                height,
                header_height,
                attr_height,
                method_height,
            },
        );
    }

    let children: Vec<Value> = diagram
        .classes
        .iter()
        .map(|c| {
            let s = &sizes[&c.id];
            json!({ "id": c.id, "width": s.width, "height": s.height })
        })
        .collect();

    let edges: Vec<Value> = diagram
        .relationships
        .iter()
        .enumerate()
        .map(|(i, rel)| {
            let mut edge =
                json!({ "id": format!("e{i}"), "sources": [rel.from], "targets": [rel.to] });
            if let Some(label) = rel.label.as_deref().filter(|l| !l.is_empty()) {
                let m = measure_multiline(label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
                edge["labels"] =
                    json!([{ "text": label, "width": m.width + 8.0, "height": m.height + 6.0 }]);
            }
            edge
        })
        .collect();

    let pad = puzzle_dsl_core::js_number(PADDING);
    let graph = json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": "DOWN",
            "elk.spacing.nodeNode": puzzle_dsl_core::js_number(NODE_SPACING),
            "elk.layered.spacing.nodeNodeBetweenLayers": puzzle_dsl_core::js_number(LAYER_SPACING),
            "elk.padding": format!("[top={pad},left={pad},bottom={pad},right={pad}]"),
            "elk.edgeRouting": "ORTHOGONAL",
            "elk.edgeLabels.placement": "CENTER",
        },
        "children": children,
        "edges": edges,
    });
    (graph, sizes)
}

/// The ELK input alone (for tests against the recorded graph).
pub fn class_elk_input(diagram: &ClassDiagram) -> Value {
    build_elk_graph(diagram).0
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

/// `layoutClassDiagramSync`.
pub fn layout_class(diagram: &ClassDiagram) -> Result<PositionedClassDiagram, String> {
    if diagram.classes.is_empty() {
        return Ok(PositionedClassDiagram::default());
    }
    let (graph, sizes) = build_elk_graph(diagram);
    let result = puzzle_dsl_elk::layout(&graph)?;
    Ok(extract(&result, diagram, &sizes))
}

fn extract(
    result: &Value,
    diagram: &ClassDiagram,
    sizes: &HashMap<String, Size>,
) -> PositionedClassDiagram {
    let lookup: HashMap<&str, &super::types::ClassNode> =
        diagram.classes.iter().map(|c| (c.id.as_str(), c)).collect();

    let mut classes = Vec::new();
    for child in result
        .get("children")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let id = child.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(cls) = lookup.get(id) {
            let size = &sizes[&cls.id];
            classes.push(PositionedClassNode {
                id: cls.id.clone(),
                label: cls.label.clone(),
                annotation: cls.annotation.clone(),
                attributes: cls.attributes.clone(),
                methods: cls.methods.clone(),
                x: num(child, "x").unwrap_or(0.0),
                y: num(child, "y").unwrap_or(0.0),
                width: num(child, "width").unwrap_or(size.width),
                height: num(child, "height").unwrap_or(size.height),
                header_height: size.header_height,
                attr_height: size.attr_height,
                method_height: size.method_height,
            });
        }
    }

    let mut relationships = Vec::new();
    let elk_edges = result
        .get("edges")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for (i, elk_edge) in elk_edges.iter().enumerate() {
        let Some(rel) = diagram.relationships.get(i) else {
            break;
        };
        let mut points = Vec::new();
        if let Some(section) = elk_edge
            .get("sections")
            .and_then(Value::as_array)
            .and_then(|s| s.first())
        {
            let pt = |v: &Value| Point {
                x: num(v, "x").unwrap_or(f64::NAN),
                y: num(v, "y").unwrap_or(f64::NAN),
            };
            if let Some(s) = section.get("startPoint") {
                points.push(pt(s));
            }
            if let Some(bends) = section.get("bendPoints").and_then(Value::as_array) {
                points.extend(bends.iter().map(pt));
            }
            if let Some(e) = section.get("endPoint") {
                points.push(pt(e));
            }
        }
        let mut label_position = None;
        if let Some(label) = elk_edge
            .get("labels")
            .and_then(Value::as_array)
            .and_then(|l| l.first())
            && let (Some(x), Some(y)) = (num(label, "x"), num(label, "y"))
        {
            label_position = Some(Point {
                x: x + num(label, "width").unwrap_or(0.0) / 2.0,
                y: y + num(label, "height").unwrap_or(0.0) / 2.0,
            });
        }
        relationships.push(PositionedClassRelationship {
            from: rel.from.clone(),
            to: rel.to.clone(),
            type_: rel.type_,
            marker_at: rel.marker_at,
            label: rel.label.clone(),
            from_cardinality: rel.from_cardinality.clone(),
            to_cardinality: rel.to_cardinality.clone(),
            points,
            label_position,
        });
    }

    PositionedClassDiagram {
        width: num(result, "width").unwrap_or(600.0),
        height: num(result, "height").unwrap_or(400.0),
        classes,
        relationships,
    }
}
