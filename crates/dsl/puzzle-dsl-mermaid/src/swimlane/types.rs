// Ported from sotola122/beautiful-mermaid src/swimlane/types.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! Parsed and positioned swimlane diagrams.

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::graph::types::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Tb,
    Bt,
    Lr,
    Rl,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Tb => "TB",
            Direction::Bt => "BT",
            Direction::Lr => "LR",
            Direction::Rl => "RL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Rectangle,
    Rounded,
    Stadium,
    Diamond,
    Circle,
}

impl Shape {
    pub fn as_str(self) -> &'static str {
        match self {
            Shape::Rectangle => "rectangle",
            Shape::Rounded => "rounded",
            Shape::Stadium => "stadium",
            Shape::Diamond => "diamond",
            Shape::Circle => "circle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    Solid,
    Dotted,
    Thick,
    None,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeKind::Solid => "solid",
            EdgeKind::Dotted => "dotted",
            EdgeKind::Thick => "thick",
            EdgeKind::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub id: String,
    pub label: String,
    pub source_order: usize,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
    pub lane_id: String,
    pub source_order: usize,
    pub span: Span,
    pub style: Option<IndexMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub kind: EdgeKind,
    pub source_order: usize,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Accessibility {
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub direction: Direction,
    pub lanes: Vec<Lane>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub accessibility: Option<Accessibility>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedNode {
    pub node: Node,
    pub box_: Rect,
}

#[derive(Debug, Clone)]
pub struct PositionedLane {
    pub lane: Lane,
    pub box_: Rect,
    pub header_box: Rect,
}

#[derive(Debug, Clone)]
pub struct RoutedEdge {
    pub edge: Edge,
    pub points: Vec<Point>,
    pub label_box: Option<Rect>,
}

/// A node face an edge attaches to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    N,
    S,
    E,
    W,
}

#[derive(Debug, Clone)]
pub struct PlannedEdgeRoute {
    pub edge_id: String,
    pub from: Side,
    pub to: Side,
    pub feedback: bool,
    pub self_loop: bool,
    pub from_port: Option<Point>,
    pub to_port: Option<Point>,
    pub elk_points: Option<Vec<Point>>,
}

#[derive(Debug, Clone)]
pub struct SwimlaneLayout {
    pub width: f64,
    pub height: f64,
    pub direction: Direction,
    pub lanes: Vec<PositionedLane>,
    pub nodes: Vec<PositionedNode>,
    pub edges: Vec<RoutedEdge>,
    pub rerouted_edges: usize,
    pub overlapping_edges: Option<usize>,
}

// --- JSON in the shape of the goldens (`ast.json`, `layout.json`) --------------------------

fn box_json(b: &Rect) -> Value {
    json!({ "x": b.x, "y": b.y, "width": b.width, "height": b.height })
}

fn span_json(s: Span) -> Value {
    json!({ "line": s.line, "column": s.column })
}

fn lane_json(l: &Lane) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("id".into(), json!(l.id));
    m.insert("label".into(), json!(l.label));
    m.insert("sourceOrder".into(), json!(l.source_order));
    m.insert("nodeIds".into(), json!(l.node_ids));
    m
}

fn node_json(n: &Node) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("id".into(), json!(n.id));
    m.insert("label".into(), json!(n.label));
    m.insert("shape".into(), json!(n.shape.as_str()));
    m.insert("laneId".into(), json!(n.lane_id));
    m.insert("sourceOrder".into(), json!(n.source_order));
    m.insert("span".into(), span_json(n.span));
    if let Some(style) = &n.style {
        m.insert(
            "style".into(),
            Value::Object(style.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
        );
    }
    m
}

fn edge_json(e: &Edge) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("id".into(), json!(e.id));
    m.insert("source".into(), json!(e.source));
    m.insert("target".into(), json!(e.target));
    if let Some(label) = &e.label {
        m.insert("label".into(), json!(label));
    }
    m.insert("kind".into(), json!(e.kind.as_str()));
    m.insert("sourceOrder".into(), json!(e.source_order));
    m.insert("span".into(), span_json(e.span));
    m
}

impl Diagram {
    /// The parse result as the golden `ast.json` records it.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("direction".into(), json!(self.direction.as_str()));
        m.insert(
            "lanes".into(),
            Value::Array(
                self.lanes
                    .iter()
                    .map(|l| Value::Object(lane_json(l)))
                    .collect(),
            ),
        );
        m.insert(
            "nodes".into(),
            Value::Array(
                self.nodes
                    .iter()
                    .map(|n| Value::Object(node_json(n)))
                    .collect(),
            ),
        );
        m.insert(
            "edges".into(),
            Value::Array(
                self.edges
                    .iter()
                    .map(|e| Value::Object(edge_json(e)))
                    .collect(),
            ),
        );
        if let Some(a) = &self.accessibility {
            let mut acc = Map::new();
            if let Some(t) = &a.title {
                acc.insert("title".into(), json!(t));
            }
            if let Some(d) = &a.description {
                acc.insert("description".into(), json!(d));
            }
            m.insert("accessibility".into(), Value::Object(acc));
        }
        Value::Object(m)
    }
}

impl SwimlaneLayout {
    /// The layout as the golden `layout.json` records it.
    pub fn to_json(&self) -> Value {
        let lanes: Vec<Value> = self
            .lanes
            .iter()
            .map(|l| {
                let mut m = lane_json(&l.lane);
                m.insert("box".into(), box_json(&l.box_));
                m.insert("headerBox".into(), box_json(&l.header_box));
                Value::Object(m)
            })
            .collect();
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .map(|n| {
                let mut m = node_json(&n.node);
                m.insert("box".into(), box_json(&n.box_));
                Value::Object(m)
            })
            .collect();
        let edges: Vec<Value> = self
            .edges
            .iter()
            .map(|e| {
                let mut m = edge_json(&e.edge);
                m.insert(
                    "points".into(),
                    Value::Array(
                        e.points
                            .iter()
                            .map(|p| json!({ "x": p.x, "y": p.y }))
                            .collect(),
                    ),
                );
                if let Some(b) = &e.label_box {
                    m.insert("labelBox".into(), box_json(b));
                }
                Value::Object(m)
            })
            .collect();
        let mut m = Map::new();
        m.insert("width".into(), json!(self.width));
        m.insert("height".into(), json!(self.height));
        m.insert("direction".into(), json!(self.direction.as_str()));
        m.insert("lanes".into(), Value::Array(lanes));
        m.insert("nodes".into(), Value::Array(nodes));
        m.insert("edges".into(), Value::Array(edges));
        m.insert("reroutedEdges".into(), json!(self.rerouted_edges));
        if let Some(o) = self.overlapping_edges {
            m.insert("overlappingEdges".into(), json!(o));
        }
        Value::Object(m)
    }
}
