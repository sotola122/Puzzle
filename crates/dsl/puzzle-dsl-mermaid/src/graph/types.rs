// Ported from sotola122/beautiful-mermaid src/types.ts (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! Parsed and positioned graphs of flowcharts and state diagrams.

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

/// Insertion-ordered style properties (`Record<string, string>`).
pub type Props = IndexMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Td,
    Tb,
    Lr,
    Bt,
    Rl,
}

impl Direction {
    /// Parses `TD|TB|LR|BT|RL` in any case.
    pub fn parse(text: &str) -> Option<Direction> {
        match text.to_ascii_uppercase().as_str() {
            "TD" => Some(Direction::Td),
            "TB" => Some(Direction::Tb),
            "LR" => Some(Direction::Lr),
            "BT" => Some(Direction::Bt),
            "RL" => Some(Direction::Rl),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Td => "TD",
            Direction::Tb => "TB",
            Direction::Lr => "LR",
            Direction::Bt => "BT",
            Direction::Rl => "RL",
        }
    }

    /// `directionToElk`.
    pub fn to_elk(self) -> &'static str {
        match self {
            Direction::Lr => "RIGHT",
            Direction::Rl => "LEFT",
            Direction::Bt => "UP",
            Direction::Td | Direction::Tb => "DOWN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeShape {
    Rectangle,
    Rounded,
    Diamond,
    Stadium,
    Circle,
    Subroutine,
    DoubleCircle,
    Hexagon,
    Cylinder,
    Asymmetric,
    Trapezoid,
    TrapezoidAlt,
    StateStart,
    StateEnd,
}

impl NodeShape {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeShape::Rectangle => "rectangle",
            NodeShape::Rounded => "rounded",
            NodeShape::Diamond => "diamond",
            NodeShape::Stadium => "stadium",
            NodeShape::Circle => "circle",
            NodeShape::Subroutine => "subroutine",
            NodeShape::DoubleCircle => "doublecircle",
            NodeShape::Hexagon => "hexagon",
            NodeShape::Cylinder => "cylinder",
            NodeShape::Asymmetric => "asymmetric",
            NodeShape::Trapezoid => "trapezoid",
            NodeShape::TrapezoidAlt => "trapezoid-alt",
            NodeShape::StateStart => "state-start",
            NodeShape::StateEnd => "state-end",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeStyle {
    Solid,
    Dotted,
    Thick,
}

impl EdgeStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeStyle::Solid => "solid",
            EdgeStyle::Dotted => "dotted",
            EdgeStyle::Thick => "thick",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MermaidNode {
    pub id: String,
    pub label: String,
    pub shape: NodeShape,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MermaidEdge {
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub style: EdgeStyle,
    pub has_arrow_start: bool,
    pub has_arrow_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MermaidSubgraph {
    pub id: String,
    pub label: String,
    pub node_ids: Vec<String>,
    pub children: Vec<MermaidSubgraph>,
    pub direction: Option<Direction>,
}

/// Key of `linkStyles`: an edge index or `default`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKey {
    Index(i64),
    Default,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MermaidGraph {
    pub direction: Direction,
    pub nodes: IndexMap<String, MermaidNode>,
    pub edges: Vec<MermaidEdge>,
    pub subgraphs: Vec<MermaidSubgraph>,
    pub class_defs: IndexMap<String, Props>,
    pub class_assignments: IndexMap<String, String>,
    pub node_styles: IndexMap<String, Props>,
    pub link_styles: IndexMap<LinkKey, Props>,
}

// --- JSON in the shape of the golden `ast.json` ------------------------------------------------

fn props_json(props: &Props) -> Value {
    Value::Object(
        props
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect::<Map<_, _>>(),
    )
}

fn map_json<K: ToString, V>(map: &IndexMap<K, V>, value: impl Fn(&V) -> Value) -> Value {
    let pairs: Vec<Value> = map
        .iter()
        .map(|(k, v)| Value::Array(vec![Value::String(k.to_string()), value(v)]))
        .collect();
    json!({ "$map": pairs })
}

fn subgraph_json(sg: &MermaidSubgraph) -> Value {
    let mut obj = Map::new();
    obj.insert("id".into(), json!(sg.id));
    obj.insert("label".into(), json!(sg.label));
    obj.insert("nodeIds".into(), json!(sg.node_ids));
    obj.insert(
        "children".into(),
        Value::Array(sg.children.iter().map(subgraph_json).collect()),
    );
    if let Some(d) = sg.direction {
        obj.insert("direction".into(), json!(d.as_str()));
    }
    Value::Object(obj)
}

impl MermaidGraph {
    /// The parse tree as `parseMermaid` returns it, serialised like the golden `ast.json`
    /// (`Map` as `{"$map": [[key, value], ...]}`, `undefined` omitted).
    pub fn to_json(&self) -> Value {
        let nodes = map_json(
            &self.nodes,
            |n| json!({ "id": n.id, "label": n.label, "shape": n.shape.as_str() }),
        );
        let edges: Vec<Value> = self
            .edges
            .iter()
            .map(|e| {
                let mut obj = Map::new();
                obj.insert("source".into(), json!(e.source));
                obj.insert("target".into(), json!(e.target));
                if let Some(label) = &e.label {
                    obj.insert("label".into(), json!(label));
                }
                obj.insert("style".into(), json!(e.style.as_str()));
                obj.insert("hasArrowStart".into(), json!(e.has_arrow_start));
                obj.insert("hasArrowEnd".into(), json!(e.has_arrow_end));
                Value::Object(obj)
            })
            .collect();
        let link_pairs: Vec<Value> = self
            .link_styles
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    LinkKey::Index(i) => json!(i),
                    LinkKey::Default => json!("default"),
                };
                Value::Array(vec![key, props_json(v)])
            })
            .collect();
        json!({
            "direction": self.direction.as_str(),
            "nodes": nodes,
            "edges": edges,
            "subgraphs": self.subgraphs.iter().map(subgraph_json).collect::<Vec<_>>(),
            "classDefs": map_json(&self.class_defs, props_json),
            "classAssignments": map_json(&self.class_assignments, |s| json!(s)),
            "nodeStyles": map_json(&self.node_styles, props_json),
            "linkStyles": { "$map": link_pairs },
        })
    }
}

// --- positioned graph -----------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedNode {
    pub id: String,
    pub label: String,
    pub shape: NodeShape,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub inline_style: Option<Props>,
}

#[derive(Debug, Clone)]
pub struct PositionedEdge {
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub style: EdgeStyle,
    pub has_arrow_start: bool,
    pub has_arrow_end: bool,
    pub points: Vec<Point>,
    pub label_position: Option<Point>,
    pub inline_style: Option<Props>,
}

#[derive(Debug, Clone)]
pub struct PositionedGroup {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub children: Vec<PositionedGroup>,
}

#[derive(Debug, Clone)]
pub struct PositionedGraph {
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<PositionedNode>,
    pub edges: Vec<PositionedEdge>,
    pub groups: Vec<PositionedGroup>,
}
