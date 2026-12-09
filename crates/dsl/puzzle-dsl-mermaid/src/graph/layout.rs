// Ported from sotola122/beautiful-mermaid src/layout-engine.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! Flowchart and state diagram layout: the ELK graph, and the post-processing of its result
//! (layer alignment, edge bundling, shape clipping).

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use super::clip::clip_edge_to_shape;
use super::parser::parse_int;
use super::types::{
    Direction, LinkKey, MermaidEdge, MermaidGraph, MermaidSubgraph, NodeShape, Point,
    PositionedEdge, PositionedGraph, PositionedGroup, PositionedNode, Props,
};
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, FONT_WEIGHT_NODE_LABEL,
    measure_multiline,
};
use puzzle_dsl_core::js_number;

/// `DEFAULTS` of `layout-engine.ts`.
const DEFAULT_PADDING: f64 = 40.0;
const DEFAULT_NODE_SPACING: f64 = 28.0;
const DEFAULT_LAYER_SPACING: f64 = 48.0;
const DEFAULT_THOROUGHNESS: u32 = 3;
/// `NODE_PADDING` and `ARROW_HEAD.width` of `styles.ts`.
const NODE_PADDING_HORIZONTAL: f64 = 20.0;
const NODE_PADDING_VERTICAL: f64 = 10.0;
const NODE_PADDING_DIAMOND_EXTRA: f64 = 24.0;
const ARROW_HEAD_WIDTH: f64 = 8.0;

/// The layout-relevant part of `RenderOptions`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutOptions {
    pub padding: f64,
    pub node_spacing: f64,
    pub layer_spacing: f64,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            padding: DEFAULT_PADDING,
            node_spacing: DEFAULT_NODE_SPACING,
            layer_spacing: DEFAULT_LAYER_SPACING,
        }
    }
}

fn estimate_node_size(label: &str, shape: NodeShape) -> (f64, f64) {
    let metrics = measure_multiline(label, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL);
    let mut width = metrics.width + NODE_PADDING_HORIZONTAL * 2.0;
    let mut height = metrics.height + NODE_PADDING_VERTICAL * 2.0;

    if shape == NodeShape::Diamond {
        let side = width.max(height) + NODE_PADDING_DIAMOND_EXTRA;
        width = side;
        height = side;
    }
    if matches!(shape, NodeShape::Circle | NodeShape::DoubleCircle) {
        let diameter = (width * width + height * height).sqrt().ceil() + 8.0;
        width = if shape == NodeShape::DoubleCircle {
            diameter + 12.0
        } else {
            diameter
        };
        height = width;
    }
    if shape == NodeShape::Hexagon {
        width += NODE_PADDING_HORIZONTAL;
    }
    if matches!(shape, NodeShape::Trapezoid | NodeShape::TrapezoidAlt) {
        width += NODE_PADDING_HORIZONTAL;
    }
    if shape == NodeShape::Asymmetric {
        width += 12.0;
    }
    if shape == NodeShape::Cylinder {
        height += 14.0;
    }
    if matches!(shape, NodeShape::StateStart | NodeShape::StateEnd) {
        return (28.0, 28.0);
    }
    (width.max(60.0), height.max(36.0))
}

// --- MermaidGraph -> ELK ---------------------------------------------------------------------

struct PortInfo {
    port_id: String,
    edge_index: usize,
    incoming: bool,
    internal_node_id: String,
}

struct CrossEdge<'a> {
    index: usize,
    edge: &'a MermaidEdge,
    source_subgraph: Option<String>,
    target_subgraph: Option<String>,
}

fn collect_subgraph_node_ids(
    sg: &MermaidSubgraph,
    node_ids: &mut HashSet<String>,
    ids: &mut HashSet<String>,
) {
    for id in &sg.node_ids {
        node_ids.insert(id.clone());
    }
    for child in &sg.children {
        ids.insert(child.id.clone());
        collect_subgraph_node_ids(child, node_ids, ids);
    }
}

fn build_node_to_subgraph(subgraphs: &[MermaidSubgraph]) -> HashMap<String, String> {
    fn traverse(sg: &MermaidSubgraph, map: &mut HashMap<String, String>) {
        for id in &sg.node_ids {
            map.insert(id.clone(), sg.id.clone());
        }
        for child in &sg.children {
            traverse(child, map);
        }
    }
    let mut map = HashMap::new();
    for sg in subgraphs {
        traverse(sg, &mut map);
    }
    map
}

fn elk_edge(index: usize, edge: &MermaidEdge, sources: &str, targets: &str) -> Value {
    let mut obj = Map::new();
    obj.insert("id".into(), json!(format!("e{index}")));
    obj.insert("sources".into(), json!([sources]));
    obj.insert("targets".into(), json!([targets]));
    if let Some(label) = edge.label.as_deref().filter(|l| !l.is_empty()) {
        let metrics = measure_multiline(label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
        obj.insert(
            "labels".into(),
            json!([{
                "text": label,
                "width": metrics.width + 8.0,
                "height": metrics.height + 6.0,
                "layoutOptions": {
                    "elk.edgeLabels.inline": "true",
                    "elk.edgeLabels.placement": "CENTER",
                },
            }]),
        );
    }
    Value::Object(obj)
}

fn node_elk(id: &str, label: &str, shape: NodeShape) -> Value {
    let (width, height) = estimate_node_size(label, shape);
    json!({ "id": id, "width": width, "height": height, "labels": [{ "text": label }] })
}

/// `mermaidToElk`: the graph as ELK's nested JSON input.
pub fn mermaid_to_elk(graph: &MermaidGraph, opts: &LayoutOptions) -> Value {
    let mut subgraph_node_ids = HashSet::new();
    let mut subgraph_ids = HashSet::new();
    for sg in &graph.subgraphs {
        subgraph_ids.insert(sg.id.clone());
        collect_subgraph_node_ids(sg, &mut subgraph_node_ids, &mut subgraph_ids);
    }
    let node_to_subgraph = build_node_to_subgraph(&graph.subgraphs);

    let mut edges_by_subgraph: HashMap<Option<String>, Vec<(usize, &MermaidEdge)>> = HashMap::new();
    edges_by_subgraph.insert(None, Vec::new());
    let mut cross_edges: Vec<CrossEdge<'_>> = Vec::new();

    for (i, edge) in graph.edges.iter().enumerate() {
        let source_sg = node_to_subgraph.get(&edge.source).cloned();
        let target_sg = node_to_subgraph.get(&edge.target).cloned();
        match (&source_sg, &target_sg) {
            (Some(s), Some(t)) if s == t => {
                edges_by_subgraph
                    .entry(Some(s.clone()))
                    .or_default()
                    .push((i, edge));
            }
            (None, None) => edges_by_subgraph.entry(None).or_default().push((i, edge)),
            _ => cross_edges.push(CrossEdge {
                index: i,
                edge,
                source_subgraph: source_sg,
                target_subgraph: target_sg,
            }),
        }
    }

    let has_direction_override = graph.subgraphs.iter().any(|sg| sg.direction.is_some());

    let padding = js_number(opts.padding);
    let mut root_options = Map::new();
    let mut set = |k: &str, v: String| {
        root_options.insert(k.to_owned(), Value::String(v));
    };
    set("elk.algorithm", "layered".into());
    set("elk.direction", graph.direction.to_elk().into());
    set("elk.spacing.nodeNode", js_number(opts.node_spacing));
    set(
        "elk.layered.spacing.nodeNodeBetweenLayers",
        js_number(opts.layer_spacing),
    );
    set("elk.spacing.edgeEdge", "12".into());
    set("elk.layered.spacing.edgeEdgeBetweenLayers", "12".into());
    set("elk.layered.spacing.edgeNodeBetweenLayers", "12".into());
    set(
        "elk.padding",
        format!("[top={padding},left={padding},bottom={padding},right={padding}]"),
    );
    set("elk.edgeRouting", "ORTHOGONAL".into());
    set(
        "elk.layered.nodePlacement.bk.fixedAlignment",
        "BALANCED".into(),
    );
    set("elk.contentAlignment", "H_CENTER V_CENTER".into());
    set("elk.layered.thoroughness", DEFAULT_THOROUGHNESS.to_string());
    set("elk.layered.highDegreeNodes.treatment", "true".into());
    set("elk.layered.highDegreeNodes.threshold", "8".into());
    if !has_direction_override {
        set(
            "elk.layered.compaction.postCompaction.strategy",
            "LEFT_RIGHT_CONSTRAINT_LOCKING".into(),
        );
    }
    set(
        "elk.layered.considerModelOrder.strategy",
        "NODES_AND_EDGES".into(),
    );
    set("elk.layered.wrapping.strategy", "OFF".into());
    set(
        "elk.hierarchyHandling",
        if has_direction_override {
            "SEPARATE"
        } else {
            "INCLUDE_CHILDREN"
        }
        .into(),
    );

    let mut subgraph_ports: HashMap<String, Vec<PortInfo>> = HashMap::new();
    if has_direction_override {
        for ce in &cross_edges {
            if let Some(sg) = &ce.source_subgraph {
                subgraph_ports
                    .entry(sg.clone())
                    .or_default()
                    .push(PortInfo {
                        port_id: format!("{sg}_out_{}", ce.index),
                        edge_index: ce.index,
                        incoming: false,
                        internal_node_id: ce.edge.source.clone(),
                    });
            }
            if let Some(sg) = &ce.target_subgraph {
                subgraph_ports
                    .entry(sg.clone())
                    .or_default()
                    .push(PortInfo {
                        port_id: format!("{sg}_in_{}", ce.index),
                        edge_index: ce.index,
                        incoming: true,
                        internal_node_id: ce.edge.target.clone(),
                    });
            }
        }
    }

    let mut children: Vec<Value> = Vec::new();
    for (id, node) in &graph.nodes {
        if !subgraph_node_ids.contains(id) && !subgraph_ids.contains(id) {
            children.push(node_elk(id, &node.label, node.shape));
        }
    }
    for sg in &graph.subgraphs {
        children.push(subgraph_to_elk(
            sg,
            graph,
            opts,
            &edges_by_subgraph,
            &subgraph_ports,
        ));
    }

    let mut edges: Vec<Value> = Vec::new();
    for (index, edge) in &edges_by_subgraph[&None] {
        edges.push(elk_edge(*index, edge, &edge.source, &edge.target));
    }
    for ce in &cross_edges {
        let sources = match (&ce.source_subgraph, has_direction_override) {
            (Some(sg), true) => format!("{sg}_out_{}", ce.index),
            _ => ce.edge.source.clone(),
        };
        let targets = match (&ce.target_subgraph, has_direction_override) {
            (Some(sg), true) => format!("{sg}_in_{}", ce.index),
            _ => ce.edge.target.clone(),
        };
        edges.push(elk_edge(ce.index, ce.edge, &sources, &targets));
    }

    json!({
        "id": "root",
        "layoutOptions": Value::Object(root_options),
        "children": children,
        "edges": edges,
    })
}

fn subgraph_to_elk(
    sg: &MermaidSubgraph,
    graph: &MermaidGraph,
    opts: &LayoutOptions,
    edges_by_subgraph: &HashMap<Option<String>, Vec<(usize, &MermaidEdge)>>,
    subgraph_ports: &HashMap<String, Vec<PortInfo>>,
) -> Value {
    let mut layout_options = Map::new();
    let mut set = |k: &str, v: String| {
        layout_options.insert(k.to_owned(), Value::String(v));
    };
    set("elk.algorithm", "layered".into());
    set("elk.padding", "[top=44,left=16,bottom=16,right=16]".into());
    set("elk.edgeRouting", "ORTHOGONAL".into());
    set("elk.contentAlignment", "H_CENTER V_CENTER".into());
    set("elk.spacing.edgeEdge", "12".into());
    set("elk.layered.spacing.edgeEdgeBetweenLayers", "12".into());
    set("elk.layered.spacing.edgeNodeBetweenLayers", "12".into());
    set(
        "elk.layered.nodePlacement.bk.fixedAlignment",
        "BALANCED".into(),
    );
    set(
        "elk.layered.spacing.nodeNodeBetweenLayers",
        js_number(opts.layer_spacing),
    );
    set("elk.spacing.nodeNode", js_number(opts.node_spacing));
    if let Some(direction) = sg.direction {
        set("elk.direction", direction.to_elk().into());
    }

    let mut obj = Map::new();
    obj.insert("id".into(), json!(sg.id));
    obj.insert("layoutOptions".into(), Value::Object(layout_options));
    if !sg.label.is_empty() {
        obj.insert("labels".into(), json!([{ "text": sg.label }]));
    }

    let ports = subgraph_ports.get(&sg.id).map_or(&[][..], Vec::as_slice);
    if !ports.is_empty() {
        obj.insert(
            "ports".into(),
            Value::Array(ports.iter().map(|p| json!({ "id": p.port_id })).collect()),
        );
    }

    let mut children: Vec<Value> = Vec::new();
    for node_id in &sg.node_ids {
        if let Some(node) = graph.nodes.get(node_id) {
            children.push(node_elk(node_id, &node.label, node.shape));
        }
    }
    for child in &sg.children {
        children.push(subgraph_to_elk(
            child,
            graph,
            opts,
            edges_by_subgraph,
            subgraph_ports,
        ));
    }
    obj.insert("children".into(), Value::Array(children));

    let mut edges: Vec<Value> = Vec::new();
    if let Some(internal) = edges_by_subgraph.get(&Some(sg.id.clone())) {
        for (index, edge) in internal {
            edges.push(elk_edge(*index, edge, &edge.source, &edge.target));
        }
    }
    for port in ports {
        let id = format!("e{}_internal", port.edge_index);
        edges.push(if port.incoming {
            json!({ "id": id, "sources": [port.port_id], "targets": [port.internal_node_id] })
        } else {
            json!({ "id": id, "sources": [port.internal_node_id], "targets": [port.port_id] })
        });
    }
    obj.insert("edges".into(), Value::Array(edges));
    Value::Object(obj)
}

// --- ELK result -> PositionedGraph -------------------------------------------------------------

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn id_of(v: &Value) -> &str {
    v.get("id").and_then(Value::as_str).unwrap_or("")
}

fn children_of(v: &Value) -> &[Value] {
    v.get("children")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

struct MarginInfo {
    left_x: f64,
    right_x: f64,
}

fn flatten_group_bounds(groups: &[PositionedGroup], out: &mut Vec<(f64, f64)>) {
    for g in groups {
        out.push((g.x, g.x + g.width));
        flatten_group_bounds(&g.children, out);
    }
}

fn collect_all_subgraph_ids(sg: &MermaidSubgraph, out: &mut HashSet<String>) {
    out.insert(sg.id.clone());
    for child in &sg.children {
        collect_all_subgraph_ids(child, out);
    }
}

fn find_subgraph<'a>(subgraphs: &'a [MermaidSubgraph], id: &str) -> Option<&'a MermaidSubgraph> {
    for sg in subgraphs {
        if sg.id == id {
            return Some(sg);
        }
        if let Some(found) = find_subgraph(&sg.children, id) {
            return Some(found);
        }
    }
    None
}

fn resolve_node_style(node_id: &str, graph: &MermaidGraph) -> Option<Props> {
    let mut result: Option<Props> = None;
    if let Some(class_name) = graph.class_assignments.get(node_id)
        && let Some(class_def) = graph.class_defs.get(class_name)
    {
        result = Some(class_def.clone());
    }
    if let Some(node_style) = graph.node_styles.get(node_id) {
        let mut merged = result.unwrap_or_default();
        for (k, v) in node_style {
            merged.insert(k.clone(), v.clone());
        }
        result = Some(merged);
    }
    result
}

fn resolve_edge_style(edge_index: usize, graph: &MermaidGraph) -> Option<Props> {
    let mut result: Option<Props> = None;
    if let Some(default) = graph.link_styles.get(&LinkKey::Default) {
        result = Some(default.clone());
    }
    if let Some(indexed) = graph.link_styles.get(&LinkKey::Index(edge_index as i64)) {
        let mut merged = result.unwrap_or_default();
        for (k, v) in indexed {
            merged.insert(k.clone(), v.clone());
        }
        result = Some(merged);
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn extract_nodes_and_groups(
    elk: &Value,
    graph: &MermaidGraph,
    subgraph_ids: &HashSet<String>,
    nodes: &mut Vec<PositionedNode>,
    groups: &mut Vec<PositionedGroup>,
    offset_x: f64,
    offset_y: f64,
) {
    for child in children_of(elk) {
        let x = num(child, "x").unwrap_or(0.0) + offset_x;
        let y = num(child, "y").unwrap_or(0.0) + offset_y;
        let width = num(child, "width").unwrap_or(0.0);
        let height = num(child, "height").unwrap_or(0.0);
        let id = id_of(child);

        if subgraph_ids.contains(id) {
            let mut child_groups = Vec::new();
            extract_nodes_and_groups(child, graph, subgraph_ids, nodes, &mut child_groups, x, y);
            let label = find_subgraph(&graph.subgraphs, id).map_or_default(|s| s.label.clone());
            groups.push(PositionedGroup {
                id: id.to_owned(),
                label,
                x,
                y,
                width,
                height,
                children: child_groups,
            });
        } else {
            if let Some(m) = graph.nodes.get(id) {
                nodes.push(PositionedNode {
                    id: id.to_owned(),
                    label: m.label.clone(),
                    shape: m.shape,
                    x,
                    y,
                    width,
                    height,
                    inline_style: resolve_node_style(id, graph),
                });
            }
            if !children_of(child).is_empty() {
                extract_nodes_and_groups(child, graph, subgraph_ids, nodes, groups, x, y);
            }
        }
    }
}

#[derive(Clone, Default)]
struct Segment {
    points: Vec<Point>,
    label_position: Option<Point>,
}

#[derive(Default)]
struct Segments {
    external: Option<Segment>,
    incoming: Option<Segment>,
    outgoing: Option<Segment>,
}

fn path_midpoint(points: &[Point]) -> Point {
    if points.is_empty() {
        return Point { x: 0.0, y: 0.0 };
    }
    if points.len() == 1 {
        return points[0];
    }
    let mut total = 0.0;
    for i in 1..points.len() {
        let dx = points[i].x - points[i - 1].x;
        let dy = points[i].y - points[i - 1].y;
        total += (dx * dx + dy * dy).sqrt();
    }
    let mut remaining = total / 2.0;
    for i in 1..points.len() {
        let dx = points[i].x - points[i - 1].x;
        let dy = points[i].y - points[i - 1].y;
        let seg_len = (dx * dx + dy * dy).sqrt();
        if remaining <= seg_len {
            let t = remaining / seg_len;
            return Point {
                x: points[i - 1].x + t * dx,
                y: points[i - 1].y + t * dy,
            };
        }
        remaining -= seg_len;
    }
    points[points.len() - 1]
}

fn collect_edge_segments(
    elk: &Value,
    segments: &mut IndexMap<usize, Segments>,
    offset_x: f64,
    offset_y: f64,
) {
    if let Some(edges) = elk.get("edges").and_then(Value::as_array) {
        for edge in edges {
            let id = id_of(edge);
            let is_internal = id.ends_with("_internal");
            let Some(edge_index) =
                parse_int(id.get(1..).unwrap_or("")).and_then(|i| usize::try_from(i).ok())
            else {
                continue;
            };

            let mut points = Vec::new();
            if let Some(section) = edge
                .get("sections")
                .and_then(Value::as_array)
                .and_then(|s| s.first())
            {
                let point = |v: &Value| Point {
                    x: num(v, "x").unwrap_or(f64::NAN) + offset_x,
                    y: num(v, "y").unwrap_or(f64::NAN) + offset_y,
                };
                if let Some(start) = section.get("startPoint") {
                    points.push(point(start));
                }
                if let Some(bends) = section.get("bendPoints").and_then(Value::as_array) {
                    points.extend(bends.iter().map(point));
                }
                if let Some(end) = section.get("endPoint") {
                    points.push(point(end));
                }
            }

            let mut label_position = None;
            if let Some(label) = edge
                .get("labels")
                .and_then(Value::as_array)
                .and_then(|l| l.first())
                && let (Some(lx), Some(ly)) = (num(label, "x"), num(label, "y"))
            {
                label_position = Some(Point {
                    x: lx + num(label, "width").unwrap_or(0.0) / 2.0 + offset_x,
                    y: ly + num(label, "height").unwrap_or(0.0) / 2.0 + offset_y,
                });
            }

            let seg = segments.entry(edge_index).or_default();
            let segment = Segment {
                points,
                label_position,
            };
            if is_internal {
                let first = |key: &str| {
                    edge.get(key)
                        .and_then(Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(Value::as_str)
                        .unwrap_or("")
                };
                let is_port = |s: &str| s.contains("_in_") || s.contains("_out_");
                if is_port(first("sources")) {
                    seg.incoming = Some(segment);
                } else if is_port(first("targets")) {
                    seg.outgoing = Some(segment);
                }
            } else {
                seg.external = Some(segment);
            }
        }
    }
    for child in children_of(elk) {
        collect_edge_segments(
            child,
            segments,
            offset_x + num(child, "x").unwrap_or(0.0),
            offset_y + num(child, "y").unwrap_or(0.0),
        );
    }
}

/// `orthogonalizeEdgePoints`: `None` when the points were left as they are.
fn orthogonalize_edge_points(
    points: &[Point],
    margins: Option<&MarginInfo>,
    edge_index: usize,
) -> Option<Vec<Point>> {
    const EDGE_SPACING: f64 = 12.0;

    if points.len() < 2 {
        return None;
    }
    let needs_work = (1..points.len()).any(|i| {
        let dx = (points[i].x - points[i - 1].x).abs();
        let dy = (points[i].y - points[i - 1].y).abs();
        dx > 1.0 && dy > 1.0
    });
    if !needs_work {
        return None;
    }
    let mut result = vec![points[0]];
    for &curr in &points[1..] {
        let prev = result[result.len() - 1];
        let dx = (curr.x - prev.x).abs();
        let dy = (curr.y - prev.y).abs();
        if dx > 1.0 && dy > 1.0 {
            if let Some(m) = margins {
                let use_right = edge_index.is_multiple_of(2);
                let offset = (edge_index / 2) as f64 * EDGE_SPACING;
                let margin_x = if use_right {
                    m.right_x + offset
                } else {
                    m.left_x - offset
                };
                result.push(Point {
                    x: margin_x,
                    y: prev.y,
                });
                result.push(Point {
                    x: margin_x,
                    y: curr.y,
                });
            } else {
                let mid_y = f64::midpoint(prev.y, curr.y);
                result.push(Point {
                    x: prev.x,
                    y: mid_y,
                });
                result.push(Point {
                    x: curr.x,
                    y: mid_y,
                });
            }
        }
        result.push(curr);
    }
    Some(result)
}

fn extract_edges(
    elk: &Value,
    graph: &MermaidGraph,
    edges: &mut Vec<PositionedEdge>,
    margins: Option<&MarginInfo>,
) {
    let mut segments: IndexMap<usize, Segments> = IndexMap::new();
    collect_edge_segments(elk, &mut segments, 0.0, 0.0);

    let mut margin_edge_index = 0usize;
    for (edge_index, seg) in &segments {
        let Some(original) = graph.edges.get(*edge_index) else {
            continue;
        };
        let mut all: Vec<Point> = Vec::new();
        if let Some(out) = seg.outgoing.as_ref().filter(|s| !s.points.is_empty()) {
            all.extend(&out.points);
        }
        if let Some(ext) = seg.external.as_ref().filter(|s| !s.points.is_empty()) {
            if all.is_empty() {
                all.extend(&ext.points);
            } else {
                all.extend(&ext.points[1..]);
            }
        }
        if let Some(inc) = seg.incoming.as_ref().filter(|s| !s.points.is_empty()) {
            if all.is_empty() {
                all.extend(&inc.points);
            } else {
                all.extend(&inc.points[1..]);
            }
        }

        let has_label = original.label.as_deref().is_some_and(|l| !l.is_empty());
        let mut label_position = None;
        if has_label && all.len() >= 2 {
            label_position = seg
                .external
                .as_ref()
                .and_then(|s| s.label_position)
                .or_else(|| Some(path_midpoint(&all)));
        }

        let ortho = orthogonalize_edge_points(&all, margins, margin_edge_index);
        let changed = ortho.is_some();
        if changed {
            margin_edge_index += 1;
        }
        let points = ortho.unwrap_or(all);
        if has_label && changed && points.len() >= 2 {
            label_position = Some(path_midpoint(&points));
        }

        edges.push(PositionedEdge {
            source: original.source.clone(),
            target: original.target.clone(),
            label: original.label.clone(),
            style: original.style,
            has_arrow_start: original.has_arrow_start,
            has_arrow_end: original.has_arrow_end,
            points,
            label_position,
            inline_style: resolve_edge_style(*edge_index, graph),
        });
    }
}

// --- layer alignment ---------------------------------------------------------------------------

fn align_layer_nodes(
    nodes: &mut [PositionedNode],
    edges: &mut [PositionedEdge],
    direction: Direction,
) {
    if nodes.is_empty() {
        return;
    }
    let horizontal = matches!(direction, Direction::Lr | Direction::Rl);

    let mut connected: HashSet<(String, String)> = HashSet::new();
    for e in edges.iter() {
        connected.insert((e.source.clone(), e.target.clone()));
        connected.insert((e.target.clone(), e.source.clone()));
    }
    let threshold = DEFAULT_LAYER_SPACING * 0.6;

    let pos = |n: &PositionedNode| if horizontal { n.x } else { n.y };
    let mut sorted: Vec<usize> = (0..nodes.len()).collect();
    sorted.sort_by(|&a, &b| {
        (pos(&nodes[a]) - pos(&nodes[b]))
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut layers: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = vec![sorted[0]];
    for i in 1..sorted.len() {
        let p = pos(&nodes[sorted[i]]);
        let prev = pos(&nodes[sorted[i - 1]]);
        let gap = p - prev;
        let has_edge_to_layer = current
            .iter()
            .any(|&n| connected.contains(&(nodes[n].id.clone(), nodes[sorted[i]].id.clone())));
        if gap <= threshold && !has_edge_to_layer {
            current.push(sorted[i]);
        } else {
            layers.push(std::mem::take(&mut current));
            current = vec![sorted[i]];
        }
    }
    layers.push(current);

    let mut deltas: HashMap<String, f64> = HashMap::new();
    for layer in &layers {
        if layer.len() <= 1 {
            continue;
        }
        let positions: Vec<f64> = layer.iter().map(|&n| pos(&nodes[n])).collect();
        let min = positions.iter().copied().fold(f64::INFINITY, f64::min);
        let max = positions.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if max - min <= 1.0 {
            continue;
        }
        let target = f64::midpoint(min, max);
        for &n in layer {
            let old = pos(&nodes[n]);
            let delta = target - old;
            if delta.abs() > 0.5 {
                if horizontal {
                    nodes[n].x = target;
                } else {
                    nodes[n].y = target;
                }
                deltas.insert(nodes[n].id.clone(), delta);
            }
        }
    }
    if deltas.is_empty() {
        return;
    }

    for edge in edges.iter_mut() {
        if edge.points.len() < 2 {
            continue;
        }
        let src_delta = deltas.get(&edge.source).copied();
        let tgt_delta = deltas.get(&edge.target).copied();

        if let Some(d) = src_delta {
            if horizontal {
                edge.points[0].x += d;
                let first_x = edge.points[0].x;
                if edge.points[1].x == first_x - d {
                    edge.points[1].x += d;
                }
            } else {
                edge.points[0].y += d;
                let first_y = edge.points[0].y;
                if edge.points[1].y == first_y - d {
                    edge.points[1].y += d;
                }
            }
        }
        if let Some(d) = tgt_delta {
            let last = edge.points.len() - 1;
            if horizontal {
                edge.points[last].x += d;
                let last_x = edge.points[last].x;
                if edge.points[last - 1].x == last_x - d {
                    edge.points[last - 1].x += d;
                }
            } else {
                edge.points[last].y += d;
                let last_y = edge.points[last].y;
                if edge.points[last - 1].y == last_y - d {
                    edge.points[last - 1].y += d;
                }
            }
        }
    }
}

// --- edge bundling -----------------------------------------------------------------------------

fn find_groups_containing_point<'a>(
    x: f64,
    y: f64,
    groups: &'a [PositionedGroup],
    out: &mut Vec<&'a PositionedGroup>,
) {
    for g in groups {
        if x >= g.x && x <= g.x + g.width && y >= g.y && y <= g.y + g.height {
            out.push(g);
            find_groups_containing_point(x, y, &g.children, out);
        }
    }
}

fn adjust_junction_for_groups(
    junction_main: f64,
    ref_x: f64,
    ref_y: f64,
    groups: &[PositionedGroup],
    direction: Direction,
) -> f64 {
    const GAP: f64 = 12.0;
    let is_lr = direction == Direction::Lr;
    let is_rl = direction == Direction::Rl;
    let is_bt = direction == Direction::Bt;
    let is_horizontal = is_lr || is_rl;

    let mut ref_groups = Vec::new();
    find_groups_containing_point(ref_x, ref_y, groups, &mut ref_groups);
    let ref_ids: HashSet<&str> = ref_groups.iter().map(|g| g.id.as_str()).collect();

    let probe_x = if is_horizontal { junction_main } else { ref_x };
    let probe_y = if is_horizontal { ref_y } else { junction_main };
    let mut junction_groups = Vec::new();
    find_groups_containing_point(probe_x, probe_y, groups, &mut junction_groups);

    let Some(crossing) = junction_groups
        .iter()
        .find(|g| !ref_ids.contains(g.id.as_str()))
    else {
        return junction_main;
    };
    if is_lr {
        return crossing.x - GAP;
    }
    if is_rl {
        return crossing.x + crossing.width + GAP;
    }
    if is_bt {
        return crossing.y + crossing.height + GAP;
    }
    crossing.y - GAP
}

fn bundle_edge_paths(
    edges: &mut [PositionedEdge],
    nodes: &[PositionedNode],
    groups: &[PositionedGroup],
    direction: Direction,
) {
    let node_map: HashMap<&str, &PositionedNode> =
        nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut processed: HashSet<usize> = HashSet::new();

    let is_lr = direction == Direction::Lr;
    let is_rl = direction == Direction::Rl;
    let is_bt = direction == Direction::Bt;
    let is_horizontal = is_lr || is_rl;

    let pt = |x: f64, y: f64| Point { x, y };

    // fan-out
    let mut fan_out: IndexMap<String, Vec<usize>> = IndexMap::new();
    for (i, e) in edges.iter().enumerate() {
        if e.source == e.target {
            continue;
        }
        fan_out.entry(e.source.clone()).or_default().push(i);
    }
    for (source_id, group) in &fan_out {
        if group.len() < 2 {
            continue;
        }
        let style = edges[group[0]].style;
        if group.iter().any(|&i| {
            edges[i].label.as_deref().is_some_and(|l| !l.is_empty()) || edges[i].style != style
        }) {
            continue;
        }
        let Some(source) = node_map.get(source_id.as_str()).copied() else {
            continue;
        };
        let forward: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&i| {
                let Some(t) = node_map.get(edges[i].target.as_str()) else {
                    return false;
                };
                if is_lr {
                    t.x > source.x + source.width
                } else if is_rl {
                    t.x + t.width < source.x
                } else if is_bt {
                    t.y + t.height < source.y
                } else {
                    t.y > source.y + source.height
                }
            })
            .collect();
        if forward.len() < 2 {
            continue;
        }
        let targets: Vec<(usize, &PositionedNode)> = forward
            .iter()
            .map(|&i| (i, node_map[edges[i].target.as_str()]))
            .collect();
        let src_cx = source.x + source.width / 2.0;
        let src_cy = source.y + source.height / 2.0;

        if is_horizontal {
            let exit_x = if is_lr {
                source.x + source.width
            } else {
                source.x
            };
            let exit_y = src_cy;
            let nearest_x = if is_lr {
                targets.iter().map(|t| t.1.x).fold(f64::INFINITY, f64::min)
            } else {
                targets
                    .iter()
                    .map(|t| t.1.x + t.1.width)
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let mut junction_x = exit_x + (nearest_x - exit_x) / 2.0;
            junction_x = adjust_junction_for_groups(junction_x, src_cx, src_cy, groups, direction);
            for &(i, target) in &targets {
                let entry_x = if is_lr {
                    target.x
                } else {
                    target.x + target.width
                };
                let entry_y = target.y + target.height / 2.0;
                edges[i].points = vec![
                    pt(exit_x, exit_y),
                    pt(junction_x, exit_y),
                    pt(junction_x, entry_y),
                    pt(entry_x, entry_y),
                ];
                processed.insert(i);
            }
        } else {
            let exit_x = src_cx;
            let exit_y = if is_bt {
                source.y
            } else {
                source.y + source.height
            };
            let nearest_y = if is_bt {
                targets
                    .iter()
                    .map(|t| t.1.y + t.1.height)
                    .fold(f64::NEG_INFINITY, f64::max)
            } else {
                targets.iter().map(|t| t.1.y).fold(f64::INFINITY, f64::min)
            };
            let mut junction_y = exit_y + (nearest_y - exit_y) / 2.0;
            junction_y = adjust_junction_for_groups(junction_y, src_cx, src_cy, groups, direction);
            for &(i, target) in &targets {
                let entry_x = target.x + target.width / 2.0;
                let entry_y = if is_bt {
                    target.y + target.height
                } else {
                    target.y
                };
                edges[i].points = vec![
                    pt(exit_x, exit_y),
                    pt(exit_x, junction_y),
                    pt(entry_x, junction_y),
                    pt(entry_x, entry_y),
                ];
                processed.insert(i);
            }
        }
    }

    // fan-in
    let mut fan_in: IndexMap<String, Vec<usize>> = IndexMap::new();
    for (i, e) in edges.iter().enumerate() {
        if processed.contains(&i) || e.source == e.target {
            continue;
        }
        fan_in.entry(e.target.clone()).or_default().push(i);
    }
    for (target_id, group) in &fan_in {
        if group.len() < 2 {
            continue;
        }
        let style = edges[group[0]].style;
        if group.iter().any(|&i| {
            edges[i].label.as_deref().is_some_and(|l| !l.is_empty()) || edges[i].style != style
        }) {
            continue;
        }
        let Some(target) = node_map.get(target_id.as_str()).copied() else {
            continue;
        };
        let forward: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&i| {
                let Some(s) = node_map.get(edges[i].source.as_str()) else {
                    return false;
                };
                if is_lr {
                    s.x + s.width < target.x
                } else if is_rl {
                    s.x > target.x + target.width
                } else if is_bt {
                    s.y > target.y + target.height
                } else {
                    s.y + s.height < target.y
                }
            })
            .collect();
        if forward.len() < 2 {
            continue;
        }
        let sources: Vec<(usize, &PositionedNode)> = forward
            .iter()
            .map(|&i| (i, node_map[edges[i].source.as_str()]))
            .collect();
        let tgt_cx = target.x + target.width / 2.0;
        let tgt_cy = target.y + target.height / 2.0;

        if is_horizontal {
            let entry_x = if is_lr {
                target.x
            } else {
                target.x + target.width
            };
            let entry_y = tgt_cy;
            let farthest_x = if is_lr {
                sources
                    .iter()
                    .map(|s| s.1.x + s.1.width)
                    .fold(f64::NEG_INFINITY, f64::max)
            } else {
                sources.iter().map(|s| s.1.x).fold(f64::INFINITY, f64::min)
            };
            let mut junction_x = farthest_x + (entry_x - farthest_x) / 2.0;
            junction_x = adjust_junction_for_groups(junction_x, tgt_cx, tgt_cy, groups, direction);
            for &(i, src) in &sources {
                let exit_x = if is_lr { src.x + src.width } else { src.x };
                let exit_y = src.y + src.height / 2.0;
                edges[i].points = vec![
                    pt(exit_x, exit_y),
                    pt(junction_x, exit_y),
                    pt(junction_x, entry_y),
                    pt(entry_x, entry_y),
                ];
            }
        } else {
            let entry_x = tgt_cx;
            let entry_y = if is_bt {
                target.y + target.height
            } else {
                target.y
            };
            let farthest_y = if is_bt {
                sources.iter().map(|s| s.1.y).fold(f64::INFINITY, f64::min)
            } else {
                sources
                    .iter()
                    .map(|s| s.1.y + s.1.height)
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let mut junction_y = farthest_y + (entry_y - farthest_y) / 2.0;
            junction_y = adjust_junction_for_groups(junction_y, tgt_cx, tgt_cy, groups, direction);
            for &(i, src) in &sources {
                let exit_x = src.x + src.width / 2.0;
                let exit_y = if is_bt { src.y } else { src.y + src.height };
                edges[i].points = vec![
                    pt(exit_x, exit_y),
                    pt(exit_x, junction_y),
                    pt(entry_x, junction_y),
                    pt(entry_x, entry_y),
                ];
            }
        }
    }
}

/// `elkToPositioned`.
fn elk_to_positioned(elk: &Value, graph: &MermaidGraph, merge_edges: bool) -> PositionedGraph {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut groups = Vec::new();

    let mut subgraph_ids = HashSet::new();
    for sg in &graph.subgraphs {
        collect_all_subgraph_ids(sg, &mut subgraph_ids);
    }
    extract_nodes_and_groups(elk, graph, &subgraph_ids, &mut nodes, &mut groups, 0.0, 0.0);

    let mut bounds = Vec::new();
    flatten_group_bounds(&groups, &mut bounds);
    let margins = (!bounds.is_empty()).then(|| MarginInfo {
        left_x: bounds.iter().map(|b| b.0).fold(f64::INFINITY, f64::min) - 20.0,
        right_x: bounds.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max) + 20.0,
    });

    extract_edges(elk, graph, &mut edges, margins.as_ref());
    align_layer_nodes(&mut nodes, &mut edges, graph.direction);
    if merge_edges {
        bundle_edge_paths(&mut edges, &nodes, &groups, graph.direction);
    }

    let node_map: HashMap<&str, &PositionedNode> =
        nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    for edge in &mut edges {
        if let Some(src) = node_map.get(edge.source.as_str()) {
            edge.points = clip_edge_to_shape(&edge.points, src, true);
        }
        if let Some(tgt) = node_map.get(edge.target.as_str()) {
            edge.points = clip_edge_to_shape(&edge.points, tgt, false);
        }
    }

    let mut width = num(elk, "width").unwrap_or(800.0);
    let mut height = num(elk, "height").unwrap_or(600.0);
    for edge in &edges {
        for p in &edge.points {
            width = width.max(p.x + ARROW_HEAD_WIDTH + DEFAULT_PADDING);
            height = height.max(p.y + ARROW_HEAD_WIDTH + DEFAULT_PADDING);
        }
        if let Some(lp) = edge.label_position {
            width = width.max(lp.x + 60.0 + DEFAULT_PADDING);
            height = height.max(lp.y + 20.0 + DEFAULT_PADDING);
        }
    }

    PositionedGraph {
        width,
        height,
        nodes,
        edges,
        groups,
    }
}

/// `layoutGraphSync`: the ELK graph, the engine, the post-processing.
pub fn layout_graph(graph: &MermaidGraph, opts: &LayoutOptions) -> Result<PositionedGraph, String> {
    let elk_input = mermaid_to_elk(graph, opts);
    let result = puzzle_dsl_elk::layout(&elk_input)?;
    Ok(elk_to_positioned(&result, graph, true))
}

/// The ELK output to positioned graph step alone, for tests against recorded ELK output.
pub fn position_elk_result(elk: &Value, graph: &MermaidGraph) -> PositionedGraph {
    elk_to_positioned(elk, graph, true)
}
