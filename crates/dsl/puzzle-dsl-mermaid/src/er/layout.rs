// Ported from sotola122/beautiful-mermaid src/er/layout.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use std::collections::HashMap;

use puzzle_dsl_core::js_number;
use serde_json::{Value, json};

use super::types::{ErDiagram, PositionedErDiagram, PositionedErEntity, PositionedErRelationship};
use crate::graph::types::Point;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, FONT_WEIGHT_NODE_LABEL,
    estimate_mono_text_width, measure_multiline, measure_text_width,
};

pub(super) const HEADER_HEIGHT: f64 = 34.0;
pub(super) const ROW_HEIGHT: f64 = 22.0;
const PADDING: f64 = 40.0;
const BOX_PAD_X: f64 = 14.0;
const MIN_WIDTH: f64 = 140.0;
const ATTR_FONT_SIZE: f64 = 11.0;
const NODE_SPACING: f64 = 70.0;
const LAYER_SPACING: f64 = 90.0;

fn build_elk_graph(diagram: &ErDiagram) -> (Value, HashMap<String, (f64, f64)>) {
    let mut sizes: HashMap<String, (f64, f64)> = HashMap::new();
    for entity in &diagram.entities {
        let header_w =
            measure_text_width(&entity.label, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL);
        let mut max_attr_w = 0.0;
        for attr in &entity.attributes {
            let keys = if attr.keys.is_empty() {
                String::new()
            } else {
                format!("  {}", attr.keys.join(","))
            };
            let text = format!("{}  {}{keys}", attr.type_, attr.name);
            let w = estimate_mono_text_width(&text, ATTR_FONT_SIZE);
            if w > max_attr_w {
                max_attr_w = w;
            }
        }
        let width = MIN_WIDTH
            .max(header_w + BOX_PAD_X * 2.0)
            .max(max_attr_w + BOX_PAD_X * 2.0);
        let height = HEADER_HEIGHT + entity.attributes.len().max(1) as f64 * ROW_HEIGHT;
        sizes.insert(entity.id.clone(), (width, height));
    }

    let children: Vec<Value> = diagram
        .entities
        .iter()
        .map(|e| {
            let (w, h) = sizes[&e.id];
            json!({ "id": e.id, "width": w, "height": h })
        })
        .collect();
    let edges: Vec<Value> = diagram
        .relationships
        .iter()
        .enumerate()
        .map(|(i, rel)| {
            let mut edge = json!({ "id": format!("e{i}"), "sources": [rel.entity1], "targets": [rel.entity2] });
            if !rel.label.is_empty() {
                let m = measure_multiline(&rel.label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
                edge["labels"] = json!([{ "text": rel.label, "width": m.width + 8.0, "height": m.height + 6.0 }]);
            }
            edge
        })
        .collect();
    let pad = js_number(PADDING);
    let graph = json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": "RIGHT",
            "elk.spacing.nodeNode": js_number(NODE_SPACING),
            "elk.layered.spacing.nodeNodeBetweenLayers": js_number(LAYER_SPACING),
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
pub fn er_elk_input(diagram: &ErDiagram) -> Value {
    build_elk_graph(diagram).0
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

/// `layoutErDiagramSync`.
pub fn layout_er(diagram: &ErDiagram) -> Result<PositionedErDiagram, String> {
    if diagram.entities.is_empty() {
        return Ok(PositionedErDiagram::default());
    }
    let (graph, sizes) = build_elk_graph(diagram);
    let result = puzzle_dsl_elk::layout(&graph)?;

    let lookup: HashMap<&str, &super::types::ErEntity> = diagram
        .entities
        .iter()
        .map(|e| (e.id.as_str(), e))
        .collect();
    let mut entities = Vec::new();
    for child in result
        .get("children")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let id = child.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(e) = lookup.get(id) {
            let (w, h) = sizes[&e.id];
            entities.push(PositionedErEntity {
                id: e.id.clone(),
                label: e.label.clone(),
                attributes: e.attributes.clone(),
                x: num(child, "x").unwrap_or(0.0),
                y: num(child, "y").unwrap_or(0.0),
                width: num(child, "width").unwrap_or(w),
                height: num(child, "height").unwrap_or(h),
                header_height: HEADER_HEIGHT,
                row_height: ROW_HEIGHT,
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
            if let Some(b) = section.get("bendPoints").and_then(Value::as_array) {
                points.extend(b.iter().map(pt));
            }
            if let Some(e) = section.get("endPoint") {
                points.push(pt(e));
            }
        }
        relationships.push(PositionedErRelationship {
            entity1: rel.entity1.clone(),
            entity2: rel.entity2.clone(),
            cardinality1: rel.cardinality1,
            cardinality2: rel.cardinality2,
            label: rel.label.clone(),
            identifying: rel.identifying,
            points,
        });
    }
    Ok(PositionedErDiagram {
        width: num(&result, "width").unwrap_or(600.0),
        height: num(&result, "height").unwrap_or(400.0),
        entities,
        relationships,
    })
}
