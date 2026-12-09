// Ported from sotola122/beautiful-mermaid src/swimlane/layout.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! Swimlane layout: two ELK passes (the first to plan edge sides, the second with fixed-side
//! ports), then the router of `routing.rs`.

use std::collections::HashMap;

use indexmap::IndexMap;
use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{diagnostic, js_number, round_to};
use serde_json::{Value, json};

use super::render::edge_label_bounds;
use super::routing::{flow_sides, project_port, route_edges};
use super::types::{
    Diagram, Direction, Node, PlannedEdgeRoute, PositionedLane, PositionedNode, Rect, RoutedEdge,
    Shape, Side, SwimlaneLayout,
};
use crate::codes;
use crate::graph::types::Point;
use crate::text::{FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL, measure_multiline};

const HEADER_H: f64 = 36.0;
const PADDING: f64 = 24.0;
const LANE_PAD_X: f64 = 16.0;
const LANE_PAD_Y: f64 = 12.0;
const NODE_SPACING: f64 = 28.0;
const LAYER_SPACING: f64 = 48.0;
const MIN_LANE: f64 = 80.0;
const SPACER: f64 = 28.0;
const SPACER_PREFIX: &str = "__swl_spacer_";
const LANE_PREFIX: &str = "swl_lane_";
const PORT_PREFIX: &str = "swl_port_";

/// Layout options of the original that swimlanes honour.
#[derive(Debug, Clone, Copy, Default)]
pub struct SwimlaneOptions {
    pub padding: Option<f64>,
    pub node_spacing: Option<f64>,
    pub layer_spacing: Option<f64>,
}

fn round(value: f64) -> f64 {
    round_to(value, 2)
}

fn round_point(p: Point) -> Point {
    Point {
        x: round(p.x),
        y: round(p.y),
    }
}

fn routing_error(message: impl Into<String>) -> Diagnostics {
    diagnostic(codes::SWL_E_ROUTING, message).into()
}

struct Roles {
    fwd_out: Side,
    fwd_in: Side,
    bwd_out: Side,
    bwd_in: Side,
    cross_in: Side,
    cross_out: Side,
}

fn side_roles(direction: Direction) -> Roles {
    let (from, to) = flow_sides(direction);
    let (cross_in, cross_out) = match direction {
        Direction::Tb | Direction::Bt => (Side::E, Side::W),
        _ => (Side::N, Side::S),
    };
    Roles {
        fwd_out: from,
        fwd_in: to,
        bwd_out: to,
        bwd_in: from,
        cross_in,
        cross_out,
    }
}

/// Faces one edge attaches to, planned between the two ELK passes.
#[derive(Clone, Copy)]
pub struct SideAssignment {
    from: Side,
    to: Side,
    feedback: bool,
    self_loop: bool,
}

fn measure_node(node: &Node) -> (f64, f64) {
    let label = if node.label.is_empty() {
        &node.id
    } else {
        &node.label
    };
    let metrics = measure_multiline(label, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL);
    let mut width = metrics.width + 20.0 * 2.0;
    let mut height = metrics.height + 10.0 * 2.0;
    if node.shape == Shape::Diamond {
        let side = width.max(height) + 24.0;
        width = side;
        height = side;
    }
    if node.shape == Shape::Circle {
        let diameter = (width * width + height * height).sqrt().ceil() + 8.0;
        width = diameter;
        height = diameter;
    }
    (width.max(60.0), height.max(36.0))
}

fn elk_direction(direction: Direction) -> &'static str {
    match direction {
        Direction::Rl => "LEFT",
        Direction::Tb => "DOWN",
        Direction::Bt => "UP",
        Direction::Lr => "RIGHT",
    }
}

fn is_column_lanes(direction: Direction) -> bool {
    matches!(direction, Direction::Lr | Direction::Rl)
}

fn collapse(points: &[Point]) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 1..points.len() - 1 {
        let prev = out[out.len() - 1];
        let cur = points[i];
        let next = points[i + 1];
        let collinear_x = (prev.x - cur.x).abs() < 0.05 && (cur.x - next.x).abs() < 0.05;
        let collinear_y = (prev.y - cur.y).abs() < 0.05 && (cur.y - next.y).abs() < 0.05;
        let between = (collinear_x
            && cur.y >= prev.y.min(next.y) - 0.05
            && cur.y <= prev.y.max(next.y) + 0.05)
            || (collinear_y
                && cur.x >= prev.x.min(next.x) - 0.05
                && cur.x <= prev.x.max(next.x) + 0.05);
        if !between {
            out.push(cur);
        }
    }
    out.push(points[points.len() - 1]);
    out
}

fn equalize_lanes(lanes: Vec<PositionedLane>, direction: Direction) -> Vec<PositionedLane> {
    if lanes.is_empty() {
        return lanes;
    }
    if is_column_lanes(direction) {
        let top = lanes.iter().map(|l| l.box_.y).fold(f64::INFINITY, f64::min);
        let bottom = lanes
            .iter()
            .map(|l| l.box_.y + l.box_.height)
            .fold(f64::NEG_INFINITY, f64::max);
        return lanes
            .into_iter()
            .map(|lane| {
                let box_ = Rect {
                    y: top,
                    height: (bottom - top).max(MIN_LANE),
                    ..lane.box_
                };
                let header_box = Rect {
                    x: lane.box_.x,
                    y: top,
                    width: lane.box_.width,
                    height: HEADER_H,
                };
                PositionedLane {
                    box_,
                    header_box,
                    ..lane
                }
            })
            .collect();
    }
    let left = lanes.iter().map(|l| l.box_.x).fold(f64::INFINITY, f64::min);
    let right = lanes
        .iter()
        .map(|l| l.box_.x + l.box_.width)
        .fold(f64::NEG_INFINITY, f64::max);
    lanes
        .into_iter()
        .map(|lane| {
            let box_ = Rect {
                x: left,
                width: (right - left).max(MIN_LANE),
                ..lane.box_
            };
            let header_box = Rect {
                x: left,
                y: lane.box_.y,
                width: (right - left).max(MIN_LANE),
                height: HEADER_H,
            };
            PositionedLane {
                box_,
                header_box,
                ..lane
            }
        })
        .collect()
}

fn abut_lanes(mut lanes: Vec<PositionedLane>, direction: Direction) -> Vec<PositionedLane> {
    if lanes.len() < 2 {
        return lanes;
    }
    let mut order: Vec<usize> = (0..lanes.len()).collect();
    if is_column_lanes(direction) {
        order.sort_by(|&a, &b| {
            let (la, lb) = (&lanes[a], &lanes[b]);
            (la.box_.x - lb.box_.x)
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(la.lane.source_order.cmp(&lb.lane.source_order))
        });
        for w in 0..order.len() - 1 {
            let gap =
                lanes[order[w + 1]].box_.x - (lanes[order[w]].box_.x + lanes[order[w]].box_.width);
            if gap > 0.5 {
                let cur = &mut lanes[order[w]];
                cur.box_.width += gap;
                cur.header_box.width += gap;
            }
        }
        return lanes;
    }
    order.sort_by(|&a, &b| {
        let (la, lb) = (&lanes[a], &lanes[b]);
        (la.box_.y - lb.box_.y)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(la.lane.source_order.cmp(&lb.lane.source_order))
    });
    for w in 0..order.len() - 1 {
        let gap =
            lanes[order[w + 1]].box_.y - (lanes[order[w]].box_.y + lanes[order[w]].box_.height);
        if gap > 0.5 {
            lanes[order[w]].box_.height += gap;
        }
    }
    lanes
}

fn is_back_edge(direction: Direction, source: &Rect, target: &Rect) -> bool {
    match direction {
        Direction::Rl => target.x > source.x + source.width,
        Direction::Bt => target.y > source.y + source.height,
        Direction::Tb => target.y + target.height < source.y,
        Direction::Lr => target.x + target.width < source.x,
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::E => "EAST",
        Side::W => "WEST",
        Side::N => "NORTH",
        Side::S => "SOUTH",
    }
}

fn side_key(side: Side) -> &'static str {
    match side {
        Side::E => "E",
        Side::W => "W",
        Side::N => "N",
        Side::S => "S",
    }
}

struct Attachment {
    edge_index: usize,
    start: bool,
    incoming: bool,
    role: Role,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Role {
    Forward,
    Backward,
    SelfLoop,
}

fn plan_edge_sides(
    diagram: &Diagram,
    boxes: &HashMap<&str, Rect>,
) -> Result<Vec<SideAssignment>, Diagnostics> {
    let roles = side_roles(diagram.direction);
    let mut assignments: Vec<SideAssignment> = Vec::new();
    for edge in &diagram.edges {
        let (Some(s), Some(t)) = (
            boxes.get(edge.source.as_str()),
            boxes.get(edge.target.as_str()),
        ) else {
            return Err(routing_error(format!("Missing endpoint for {}", edge.id)));
        };
        assignments.push(if edge.source == edge.target {
            SideAssignment {
                from: roles.fwd_out,
                to: roles.bwd_in,
                feedback: false,
                self_loop: true,
            }
        } else if is_back_edge(diagram.direction, s, t) {
            SideAssignment {
                from: roles.bwd_out,
                to: roles.bwd_in,
                feedback: true,
                self_loop: false,
            }
        } else {
            SideAssignment {
                from: roles.fwd_out,
                to: roles.fwd_in,
                feedback: false,
                self_loop: false,
            }
        });
    }

    let mut groups: IndexMap<String, Vec<Attachment>> = IndexMap::new();
    for (i, edge) in diagram.edges.iter().enumerate() {
        let a = assignments[i];
        let role = if a.self_loop {
            Role::SelfLoop
        } else if a.feedback {
            Role::Backward
        } else {
            Role::Forward
        };
        groups
            .entry(format!("{}:{}", edge.source, side_key(a.from)))
            .or_default()
            .push(Attachment {
                edge_index: i,
                start: true,
                incoming: false,
                role,
            });
        groups
            .entry(format!("{}:{}", edge.target, side_key(a.to)))
            .or_default()
            .push(Attachment {
                edge_index: i,
                start: false,
                incoming: true,
                role,
            });
    }
    for list in groups.values() {
        let has_out = list.iter().any(|a| !a.incoming);
        let has_in = list.iter().any(|a| a.incoming);
        if !has_out || !has_in {
            continue;
        }
        for item in list {
            if item.role != Role::Backward {
                continue;
            }
            let side = if item.incoming {
                roles.cross_in
            } else {
                roles.cross_out
            };
            if item.start {
                assignments[item.edge_index].from = side;
            } else {
                assignments[item.edge_index].to = side;
            }
        }
    }
    Ok(assignments)
}

#[derive(Default)]
struct Harvest {
    boxes: HashMap<String, Rect>,
    ports: HashMap<String, Point>,
    sections: HashMap<String, Vec<Point>>,
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn harvest(node: &Value, origin_x: f64, origin_y: f64, out: &mut Harvest) {
    let x = origin_x + num(node, "x").unwrap_or(0.0);
    let y = origin_y + num(node, "y").unwrap_or(0.0);
    let id = node
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    out.boxes.insert(
        id,
        Rect {
            x: round(x),
            y: round(y),
            width: round(num(node, "width").unwrap_or(0.0)),
            height: round(num(node, "height").unwrap_or(0.0)),
        },
    );
    for port in node
        .get("ports")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let pid = port
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        out.ports.insert(
            pid,
            Point {
                x: x + num(port, "x").unwrap_or(0.0),
                y: y + num(port, "y").unwrap_or(0.0),
            },
        );
    }
    for edge in node
        .get("edges")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let Some(section) = edge
            .get("sections")
            .and_then(Value::as_array)
            .and_then(|s| s.first())
        else {
            continue;
        };
        let pt = |v: &Value| Point {
            x: origin_x + num(v, "x").unwrap_or(f64::NAN),
            y: origin_y + num(v, "y").unwrap_or(f64::NAN),
        };
        let mut points = Vec::new();
        if let Some(s) = section.get("startPoint") {
            points.push(pt(s));
        }
        if let Some(b) = section.get("bendPoints").and_then(Value::as_array) {
            points.extend(b.iter().map(pt));
        }
        if let Some(e) = section.get("endPoint") {
            points.push(pt(e));
        }
        let eid = edge
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        out.sections.insert(eid, points);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        harvest(child, x, y, out);
    }
}

/// The ELK graph of a swimlane diagram; `assignments` (per edge) adds the fixed-side ports.
pub fn build_elk_graph(
    diagram: &Diagram,
    options: &SwimlaneOptions,
    assignments: Option<&[SideAssignment]>,
) -> Value {
    let padding = options.padding.unwrap_or(PADDING);
    let node_spacing = options.node_spacing.unwrap_or(NODE_SPACING);
    let layer_spacing = options.layer_spacing.unwrap_or(LAYER_SPACING);
    let sizes: HashMap<&str, (f64, f64)> = diagram
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), measure_node(n)))
        .collect();

    let (flow_from, flow_to) = flow_sides(diagram.direction);
    // ports per node, in edge order
    let mut ports: HashMap<&str, Vec<(String, Side, usize)>> = HashMap::new();
    let mut counters: HashMap<String, usize> = HashMap::new();
    for (i, edge) in diagram.edges.iter().enumerate() {
        let a = assignments.map(|a| a[i]);
        for (node_id, end, side) in [
            (edge.source.as_str(), "s", a.map_or(flow_from, |a| a.from)),
            (edge.target.as_str(), "t", a.map_or(flow_to, |a| a.to)),
        ] {
            let key = format!("{node_id}:{}", side_key(side));
            let index = *counters.get(&key).unwrap_or(&0);
            counters.insert(key, index + 1);
            ports.entry(node_id).or_default().push((
                format!("{PORT_PREFIX}{}_{end}", edge.id),
                side,
                index,
            ));
        }
    }

    let mut by_lane: HashMap<&str, Vec<&Node>> = HashMap::new();
    for node in &diagram.nodes {
        by_lane.entry(node.lane_id.as_str()).or_default().push(node);
    }
    for list in by_lane.values_mut() {
        list.sort_by_key(|n| n.source_order);
    }

    let pad = |v: f64| js_number(v);
    let children: Vec<Value> = diagram
        .lanes
        .iter()
        .enumerate()
        .map(|(index, lane)| {
            let header_w = measure_multiline(&lane.label, 13.0, 700.0).width + 24.0;
            let members = by_lane.get(lane.id.as_str()).map_or(&[][..], Vec::as_slice);
            let mut kids: Vec<Value> = members
                .iter()
                .map(|node| {
                    let (w, h) = sizes[node.id.as_str()];
                    let node_ports: Vec<Value> = ports
                        .get(node.id.as_str())
                        .map_or(&[][..], Vec::as_slice)
                        .iter()
                        .map(|(id, side, idx)| {
                            json!({
                                "id": id,
                                "width": 0,
                                "height": 0,
                                "layoutOptions": {
                                    "elk.port.side": side_name(*side),
                                    "elk.port.index": idx.to_string(),
                                },
                            })
                        })
                        .collect();
                    json!({
                        "id": node.id,
                        "width": w,
                        "height": h,
                        "layoutOptions": {
                            "elk.partitioning.partition": index.to_string(),
                            "elk.portConstraints": "FIXED_ORDER",
                        },
                        "ports": node_ports,
                    })
                })
                .collect();
            if kids.is_empty() {
                kids.push(json!({
                    "id": format!("{SPACER_PREFIX}{}", lane.id),
                    "width": SPACER,
                    "height": SPACER,
                    "layoutOptions": { "elk.partitioning.partition": index.to_string() },
                }));
            }
            let min_w = MIN_LANE.max(header_w);
            let min_h = HEADER_H + LANE_PAD_Y * 2.0 + SPACER;
            json!({
                "id": format!("{LANE_PREFIX}{}", lane.id),
                "layoutOptions": {
                    "elk.padding": format!(
                        "[top={},left={},bottom={},right={}]",
                        pad(HEADER_H + LANE_PAD_Y), pad(LANE_PAD_X), pad(LANE_PAD_Y), pad(LANE_PAD_X)
                    ),
                    "elk.partitioning.partition": index.to_string(),
                    "elk.nodeSize.constraints": "MINIMUM_SIZE",
                    "elk.nodeSize.minimum": format!("({},{})", js_number(round(min_w)), js_number(round(min_h))),
                },
                "children": kids,
            })
        })
        .collect();

    let edges: Vec<Value> = diagram
        .edges
        .iter()
        .map(|edge| {
            let mut e = json!({
                "id": edge.id,
                "sources": [format!("{PORT_PREFIX}{}_s", edge.id)],
                "targets": [format!("{PORT_PREFIX}{}_t", edge.id)],
            });
            if let Some(label) = edge.label.as_deref().filter(|l| !l.is_empty()) {
                let m = measure_multiline(label, 12.0, 400.0);
                e["labels"] =
                    json!([{ "text": label, "width": m.width + 8.0, "height": m.height + 6.0 }]);
            }
            e
        })
        .collect();

    json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": elk_direction(diagram.direction),
            "elk.edgeRouting": "ORTHOGONAL",
            "elk.hierarchyHandling": "INCLUDE_CHILDREN",
            "elk.partitioning.activate": "true",
            "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
            "elk.layered.crossingMinimization.forceNodeModelOrder": "true",
            "elk.layered.nodePlacement.bk.fixedAlignment": "BALANCED",
            "elk.spacing.nodeNode": js_number(node_spacing),
            "elk.layered.spacing.nodeNodeBetweenLayers": js_number(layer_spacing),
            "elk.spacing.edgeEdge": "16",
            "elk.spacing.edgeNode": "18",
            "elk.spacing.portPort": "8",
            "elk.layered.spacing.edgeNodeBetweenLayers": "24",
            "elk.layered.crossingMinimization.hierarchicalSweepiness": "1",
            "elk.layered.thoroughness": "3",
            "elk.contentAlignment": "H_CENTER V_CENTER",
            "elk.portConstraints": "FREE",
            "elk.padding": format!("[top={0},left={0},bottom={0},right={0}]", js_number(padding)),
            "elk.edgeLabels.placement": "CENTER",
        },
        "children": children,
        "edges": edges,
    })
}

/// The ELK graphs of the two passes (for tests against the recorded graphs).
pub fn elk_inputs(
    diagram: &Diagram,
    options: &SwimlaneOptions,
) -> Result<(Value, Value), Diagnostics> {
    let first = build_elk_graph(diagram, options, None);
    let first_result = puzzle_dsl_elk::layout(&first).map_err(routing_error)?;
    let mut harvested = Harvest::default();
    harvest(&first_result, 0.0, 0.0, &mut harvested);
    let boxes = node_boxes(diagram, &harvested)?;
    let assignments = plan_edge_sides(diagram, &boxes)?;
    let second = build_elk_graph(diagram, options, Some(&assignments));
    Ok((first, second))
}

fn node_boxes<'a>(
    diagram: &'a Diagram,
    h: &Harvest,
) -> Result<HashMap<&'a str, Rect>, Diagnostics> {
    let mut map = HashMap::new();
    for node in &diagram.nodes {
        let Some(b) = h.boxes.get(&node.id) else {
            return Err(routing_error(format!("Missing ELK box for {}", node.id)));
        };
        map.insert(node.id.as_str(), *b);
    }
    Ok(map)
}

#[derive(Default)]
struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Bounds {
    fn empty() -> Bounds {
        Bounds {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        }
    }

    fn include_box(&mut self, b: &Rect) {
        self.min_x = self.min_x.min(b.x);
        self.min_y = self.min_y.min(b.y);
        self.max_x = self.max_x.max(b.x + b.width);
        self.max_y = self.max_y.max(b.y + b.height);
    }

    fn include_point(&mut self, p: Point, pad: f64) {
        self.min_x = self.min_x.min(p.x - pad);
        self.min_y = self.min_y.min(p.y - pad);
        self.max_x = self.max_x.max(p.x + pad);
        self.max_y = self.max_y.max(p.y + pad);
    }
}

fn content_bounds(
    lanes: &[PositionedLane],
    nodes: &[PositionedNode],
    edges: &[RoutedEdge],
) -> Bounds {
    let mut bounds = Bounds::empty();
    for lane in lanes {
        bounds.include_box(&lane.box_);
        bounds.include_box(&lane.header_box);
    }
    for node in nodes {
        bounds.include_box(&node.box_);
    }
    for edge in edges {
        for p in &edge.points {
            bounds.include_point(*p, 1.0);
        }
        if let Some(label) = edge_label_bounds(edge) {
            bounds.include_box(&label);
        }
        if edge.edge.kind != super::types::EdgeKind::None && edge.points.len() >= 2 {
            let last = edge.points[edge.points.len() - 1];
            let prev = edge.points[edge.points.len() - 2];
            let dx = last.x - prev.x;
            let dy = last.y - prev.y;
            let h = dx.hypot(dy);
            let length = if h == 0.0 { 1.0 } else { h };
            bounds.include_point(
                Point {
                    x: last.x + (dx / length) * 2.0,
                    y: last.y + (dy / length) * 2.0,
                },
                2.5,
            );
        }
    }
    bounds
}

fn shift_box(b: &Rect, dx: f64, dy: f64) -> Rect {
    Rect {
        x: round(b.x + dx),
        y: round(b.y + dy),
        width: b.width,
        height: b.height,
    }
}

/// `layoutSwimlane`.
pub fn layout_swimlane(
    diagram: &Diagram,
    options: &SwimlaneOptions,
) -> Result<SwimlaneLayout, Diagnostics> {
    if diagram.lanes.is_empty() {
        return Ok(SwimlaneLayout {
            width: 0.0,
            height: 0.0,
            direction: diagram.direction,
            lanes: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            rerouted_edges: 0,
            overlapping_edges: None,
        });
    }

    let first = build_elk_graph(diagram, options, None);
    let first_result = puzzle_dsl_elk::layout(&first).map_err(routing_error)?;
    let mut first_harvest = Harvest::default();
    harvest(&first_result, 0.0, 0.0, &mut first_harvest);
    let first_boxes = node_boxes(diagram, &first_harvest)?;
    let assignments = plan_edge_sides(diagram, &first_boxes)?;

    let second = build_elk_graph(diagram, options, Some(&assignments));
    let result = puzzle_dsl_elk::layout(&second).map_err(routing_error)?;
    let mut harvested = Harvest::default();
    harvest(&result, 0.0, 0.0, &mut harvested);

    let mut nodes: Vec<PositionedNode> = Vec::new();
    for node in &diagram.nodes {
        let Some(b) = harvested.boxes.get(&node.id) else {
            return Err(routing_error(format!("Missing ELK box for {}", node.id)));
        };
        nodes.push(PositionedNode {
            node: node.clone(),
            box_: *b,
        });
    }
    let by_id: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node.id.as_str(), i))
        .collect();

    let mut raw_lanes: Vec<PositionedLane> = Vec::new();
    for lane in &diagram.lanes {
        let Some(b) = harvested.boxes.get(&format!("{LANE_PREFIX}{}", lane.id)) else {
            return Err(routing_error(format!(
                "Missing ELK lane box for {}",
                lane.id
            )));
        };
        raw_lanes.push(PositionedLane {
            lane: lane.clone(),
            box_: *b,
            header_box: Rect {
                x: b.x,
                y: b.y,
                width: b.width,
                height: HEADER_H,
            },
        });
    }
    let lanes = abut_lanes(
        equalize_lanes(raw_lanes, diagram.direction),
        diagram.direction,
    );

    let draft = SwimlaneLayout {
        width: num(&result, "width").unwrap_or(0.0),
        height: num(&result, "height").unwrap_or(0.0),
        direction: diagram.direction,
        lanes: lanes.clone(),
        nodes: nodes.clone(),
        edges: Vec::new(),
        rerouted_edges: 0,
        overlapping_edges: None,
    };

    let plan: Vec<PlannedEdgeRoute> = diagram
        .edges
        .iter()
        .enumerate()
        .map(|(i, edge)| {
            let a = assignments[i];
            let source = by_id.get(edge.source.as_str()).map(|&k| &nodes[k]);
            let target = by_id.get(edge.target.as_str()).map(|&k| &nodes[k]);
            let from_raw = harvested.ports.get(&format!("{PORT_PREFIX}{}_s", edge.id));
            let to_raw = harvested.ports.get(&format!("{PORT_PREFIX}{}_t", edge.id));
            PlannedEdgeRoute {
                edge_id: edge.id.clone(),
                from: a.from,
                to: a.to,
                feedback: a.feedback,
                self_loop: a.self_loop,
                from_port: source
                    .zip(from_raw)
                    .map(|(s, p)| project_port(&s.box_, a.from, s.node.shape.as_str(), *p)),
                to_port: target
                    .zip(to_raw)
                    .map(|(t, p)| project_port(&t.box_, a.to, t.node.shape.as_str(), *p)),
                elk_points: harvested.sections.get(&edge.id).cloned(),
            }
        })
        .collect();

    let routed_result = route_edges(diagram, &draft, &plan)?;
    let routed: Vec<RoutedEdge> = routed_result
        .edges
        .into_iter()
        .map(|e| {
            let rounded: Vec<Point> = e.points.iter().map(|p| round_point(*p)).collect();
            RoutedEdge {
                points: collapse(&rounded),
                ..e
            }
        })
        .collect();

    let bounds = content_bounds(&lanes, &nodes, &routed);
    let margin = options.padding.unwrap_or(PADDING) / 2.0;
    let finite = bounds.min_x.is_finite() && bounds.min_y.is_finite();
    let shift_x = if finite {
        (margin - bounds.min_x).max(0.0)
    } else {
        0.0
    };
    let shift_y = if finite {
        (margin - bounds.min_y).max(0.0)
    } else {
        0.0
    };
    let (shifted_lanes, shifted_nodes, shifted_edges) = if shift_x == 0.0 && shift_y == 0.0 {
        (lanes, nodes, routed)
    } else {
        (
            lanes
                .into_iter()
                .map(|l| PositionedLane {
                    box_: shift_box(&l.box_, shift_x, shift_y),
                    header_box: shift_box(&l.header_box, shift_x, shift_y),
                    ..l
                })
                .collect(),
            nodes
                .into_iter()
                .map(|n| PositionedNode {
                    box_: shift_box(&n.box_, shift_x, shift_y),
                    ..n
                })
                .collect(),
            routed
                .into_iter()
                .map(|e| RoutedEdge {
                    points: e
                        .points
                        .iter()
                        .map(|p| Point {
                            x: round(p.x + shift_x),
                            y: round(p.y + shift_y),
                        })
                        .collect(),
                    label_box: e.label_box.map(|b| shift_box(&b, shift_x, shift_y)),
                    ..e
                })
                .collect(),
        )
    };

    let width = if finite {
        round(bounds.max_x + shift_x + margin)
    } else {
        round(margin * 2.0)
    };
    let height = if finite {
        round(bounds.max_y + shift_y + margin)
    } else {
        round(margin * 2.0)
    };

    Ok(SwimlaneLayout {
        width: width.max(1.0),
        height: height.max(1.0),
        direction: diagram.direction,
        lanes: shifted_lanes,
        nodes: shifted_nodes,
        edges: shifted_edges,
        rerouted_edges: routed_result.rerouted_edges,
        overlapping_edges: Some(routed_result.overlapping_edges),
    })
}
