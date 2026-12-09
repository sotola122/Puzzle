// Ported from sotola122/beautiful-mermaid src/swimlane/parser.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! The swimlane DSL parser.

use indexmap::IndexMap;
use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{diagnostic, diagnostic_at};

use super::types::{Accessibility, Diagram, Direction, Edge, EdgeKind, Lane, Node, Shape, Span};
use crate::codes;

fn fail(code: &'static str, message: impl Into<String>, line: Option<u32>) -> Diagnostics {
    match line {
        Some(l) => diagnostic_at(code, message, l, 0).into(),
        None => diagnostic(code, message).into(),
    }
}

const ALLOWED_STYLE: [&str; 5] = [
    "fill",
    "stroke",
    "color",
    "stroke-width",
    "stroke-dasharray",
];

fn span(line: u32) -> Span {
    Span { line, column: 0 }
}

fn split_statements(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for ch in line.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            current.push(ch);
            continue;
        }
        if "([{".contains(ch) {
            depth += 1;
        }
        if ")]}".contains(ch) {
            depth = depth.saturating_sub(1);
        }
        if ch == ';' && depth == 0 {
            if !current.trim().is_empty() {
                out.push(current.trim().to_owned());
            }
            current.clear();
            continue;
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_owned());
    }
    out
}

fn unquote(value: &str) -> String {
    let t = value.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        // `slice(1, -1)`; a lone quote leaves nothing.
        return t.get(1..t.len().saturating_sub(1)).unwrap_or("").to_owned();
    }
    re!(r"(?i)<br\s*/?>").replace_all(t, "\n").into_owned()
}

fn parse_direction(token: Option<&str>) -> Result<Direction, Diagnostics> {
    let value = token.unwrap_or("LR").to_uppercase();
    match value.as_str() {
        "TD" | "TB" => Ok(Direction::Tb),
        "BT" => Ok(Direction::Bt),
        "LR" => Ok(Direction::Lr),
        "RL" => Ok(Direction::Rl),
        _ => Err(fail(
            codes::SWL_E_DIRECTION,
            format!("unsupported direction {}", token.unwrap_or("undefined")),
            None,
        )),
    }
}

fn slug_id(label: &str, fallback: &str) -> String {
    let slug = re!(r"[^A-Za-z0-9_]+").replace_all(label, "_");
    let slug = re!(r"^_+|_+$").replace_all(&slug, "").into_owned();
    if re!(r"^[A-Za-z_][A-Za-z0-9_-]*$").is_match(&slug) {
        slug
    } else {
        fallback.to_owned()
    }
}

fn parse_lane_header(line: &str, fallback_id: &str) -> Option<(String, String)> {
    if let Some(c) = re!(r#"^lane\s+([A-Za-z_][A-Za-z0-9_-]*)\s+("[^"]*"|'[^']*')$"#).captures(line)
    {
        return Some((c[1].to_owned(), unquote(&c[2])));
    }
    if let Some(c) = re!(r"^lane\s+([A-Za-z_][A-Za-z0-9_-]*)$").captures(line) {
        return Some((c[1].to_owned(), c[1].to_owned()));
    }
    if let Some(c) = re!(r#"^lane\s+("[^"]*"|'[^']*')$"#).captures(line) {
        let label = unquote(&c[1]);
        return Some((slug_id(&label, fallback_id), label));
    }
    None
}

#[derive(Clone)]
struct ParsedNode {
    id: String,
    label: String,
    shape: Shape,
}

fn parse_quoted_node(line: &str) -> Option<ParsedNode> {
    let c = re!(r#"^([A-Za-z_][A-Za-z0-9_-]*)\s+("[^"]*"|'[^']*')$"#).captures(line)?;
    Some(ParsedNode {
        id: c[1].to_owned(),
        label: unquote(&c[2]),
        shape: Shape::Rectangle,
    })
}

fn parse_node_shape(raw: &str) -> Option<ParsedNode> {
    let make = |c: &regex::Captures<'_>, shape: Shape| ParsedNode {
        id: c[1].to_owned(),
        label: unquote(&c[2]),
        shape,
    };
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)\(\[([^\]]*)\]\)$").captures(raw) {
        return Some(make(&c, Shape::Stadium));
    }
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)\(\((.*)\)\)$").captures(raw) {
        return Some(make(&c, Shape::Circle));
    }
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)\{([^}]*)\}$").captures(raw) {
        return Some(make(&c, Shape::Diamond));
    }
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)\(([^)]*)\)$").captures(raw) {
        return Some(make(&c, Shape::Rounded));
    }
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)\[([^\]]*)\]$").captures(raw) {
        return Some(make(&c, Shape::Rectangle));
    }
    if let Some(c) = re!(r"^([A-Za-z_][A-Za-z0-9_-]*)$").captures(raw) {
        return Some(ParsedNode {
            id: c[1].to_owned(),
            label: c[1].to_owned(),
            shape: Shape::Rectangle,
        });
    }
    None
}

enum SubgraphHeader {
    Header(String, String),
    None,
}

fn parse_subgraph_header(line: &str) -> Result<SubgraphHeader, Diagnostics> {
    if let Some(c) = re!(r"^subgraph\s+([A-Za-z_][A-Za-z0-9_-]*)\s*\[\s*(.+?)\s*\]$").captures(line)
    {
        return Ok(SubgraphHeader::Header(c[1].to_owned(), unquote(&c[2])));
    }
    if let Some(c) = re!(r"^subgraph\s+([A-Za-z_][A-Za-z0-9_-]*)$").captures(line) {
        return Ok(SubgraphHeader::Header(c[1].to_owned(), c[1].to_owned()));
    }
    if re!(r"^subgraph\s+").is_match(line) {
        return Err(fail(codes::SWL_E_LANE, line, None));
    }
    Ok(SubgraphHeader::None)
}

fn kind_from_op(op: &str) -> EdgeKind {
    match op {
        "-.->" => EdgeKind::Dotted,
        "==>" => EdgeKind::Thick,
        "---" => EdgeKind::None,
        _ => EdgeKind::Solid,
    }
}

const OP_SEARCH: &str = r"\s*(-->\|[^|]+\||->\|[^|]+\||-->|---|-\.->|==>|->)";

/// `takeEdgeOp`: the operator, its label, and the rest of the text.
fn take_edge_op(input: &str) -> Option<(String, Option<String>, String)> {
    if let Some(c) = re!(r"^(?:-->|->)\|([^|]+)\|\s*").captures(input) {
        return Some((
            "-->".to_owned(),
            Some(c[1].to_owned()),
            input[c[0].len()..].to_owned(),
        ));
    }
    let c = re!(r"^(-->|---|-\.->|==>|->)\s*").captures(input)?;
    Some((c[1].to_owned(), None, input[c[0].len()..].to_owned()))
}

fn parse_edge(
    line: &str,
    source_order: usize,
    line_no: u32,
) -> Option<(Vec<Edge>, Vec<ParsedNode>)> {
    let mut edges: Vec<Edge> = Vec::new();
    let mut nodes: Vec<ParsedNode> = Vec::new();
    let mut rest = line.trim().to_owned();
    let first_end = re!(OP_SEARCH).find(&rest)?.start();
    let head = rest[..first_end].trim().to_owned();
    let mut previous = parse_node_shape(&head).or_else(|| parse_quoted_node(&head))?;
    rest = rest[first_end..].trim().to_owned();
    nodes.push(previous.clone());
    while !rest.is_empty() {
        let (op, label, after) = take_edge_op(&rest)?;
        rest = after;
        let next_op = re!(OP_SEARCH).find(&rest).map(|m| m.start());
        let node_raw = match next_op {
            Some(i) => rest[..i].trim().to_owned(),
            None => rest.trim().to_owned(),
        };
        let next = parse_node_shape(&node_raw)
            .or_else(|| parse_quoted_node(&node_raw))
            .or_else(|| parse_node_shape(re!(r"\|.*$").replace(&node_raw, "").trim()))?;
        nodes.push(next.clone());
        edges.push(Edge {
            id: format!("e{}", source_order + edges.len()),
            source: previous.id.clone(),
            target: next.id.clone(),
            label,
            kind: kind_from_op(&op),
            source_order: source_order + edges.len(),
            span: span(line_no),
        });
        previous = next;
        rest = match next_op {
            Some(i) => rest[i..].trim().to_owned(),
            None => String::new(),
        };
    }
    if edges.is_empty() {
        None
    } else {
        Some((edges, nodes))
    }
}

/// `parseSwimlane`.
pub fn parse_swimlane(source: &str) -> Result<Diagram, Diagnostics> {
    fn add_node(nodes: &mut Vec<Node>, node: Node) -> Result<(), Diagnostics> {
        let existing = nodes.iter().position(|n| n.id == node.id);
        if let Some(i) = existing
            && nodes[i].lane_id != node.lane_id
        {
            return Err(fail(
                codes::SWL_E_LANE,
                node.id.clone(),
                Some(node.span.line),
            ));
        }
        match existing {
            None => nodes.push(node),
            Some(i) => {
                let label = if node.label == node.id {
                    nodes[i].label.clone()
                } else {
                    node.label.clone()
                };
                let shape = if node.shape == Shape::Rectangle {
                    nodes[i].shape
                } else {
                    node.shape
                };
                nodes[i].label = label;
                nodes[i].shape = shape;
            }
        }
        Ok(())
    }

    let text = source.replace("\r\n", "\n");
    let mut header_seen = false;
    let mut direction = Direction::Lr;
    let mut lanes: Vec<Lane> = Vec::new();
    let mut nodes: Vec<Node> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut current_lane: Option<String> = None;
    let mut lane_depth = 0usize;
    let mut lane_keyword_mode = false;
    let mut acc_title: Option<String> = None;
    let mut acc_descr: Option<String> = None;
    let mut source_order = 0usize;

    for (i, raw) in text.split('\n').enumerate() {
        let line_no = i as u32 + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        if re!(r"^(---|\.\.\.)").is_match(trimmed)
            || trimmed.starts_with("%%{")
            || trimmed.starts_with("init:")
        {
            return Err(fail(codes::SWL_E_UNSUPPORTED, trimmed, Some(line_no)));
        }
        for statement in split_statements(trimmed) {
            let statement = statement.as_str();
            if !header_seen {
                let Some(h) = re!(r"(?i)^swimlane(?:-beta)?(?:\s+(\S+))?$").captures(statement)
                else {
                    return Err(fail(codes::SWL_E_HEADER, statement, Some(line_no)));
                };
                direction = parse_direction(h.get(1).map(|m| m.as_str()))?;
                header_seen = true;
                continue;
            }
            if let Some(c) = re!(r"^accTitle:\s*(.*)$").captures(statement) {
                acc_title = Some(c[1].to_owned());
                continue;
            }
            if let Some(c) = re!(r"^accDescr:\s*(.*)$").captures(statement) {
                acc_descr = Some(c[1].to_owned());
                continue;
            }
            if re!(r"^accDescr\s*\{").is_match(statement) {
                return Err(fail(codes::SWL_E_UNSUPPORTED, statement, Some(line_no)));
            }
            if let Some((id, label)) = parse_lane_header(statement, &format!("lane{}", lanes.len()))
            {
                if lane_depth > 0 {
                    return Err(fail(codes::SWL_E_NESTED, statement, Some(line_no)));
                }
                if lanes.iter().any(|l| l.id == id) {
                    return Err(fail(codes::SWL_E_LANE, id, Some(line_no)));
                }
                lane_keyword_mode = true;
                current_lane = Some(id.clone());
                lanes.push(Lane {
                    id,
                    label,
                    source_order: lanes.len(),
                    node_ids: Vec::new(),
                });
                continue;
            }
            if let SubgraphHeader::Header(id, label) = parse_subgraph_header(statement)? {
                if lane_depth > 0 || lane_keyword_mode {
                    return Err(fail(codes::SWL_E_NESTED, statement, Some(line_no)));
                }
                if lanes.iter().any(|l| l.id == id) {
                    return Err(fail(codes::SWL_E_LANE, id, Some(line_no)));
                }
                current_lane = Some(id.clone());
                lanes.push(Lane {
                    id,
                    label,
                    source_order: lanes.len(),
                    node_ids: Vec::new(),
                });
                lane_depth = 1;
                continue;
            }
            if statement == "end" {
                if lane_keyword_mode && lane_depth == 0 {
                    current_lane = None;
                    continue;
                }
                if lane_depth != 1 {
                    return Err(fail(codes::SWL_E_END, statement, Some(line_no)));
                }
                lane_depth = 0;
                current_lane = None;
                continue;
            }
            if re!(r"^(classDef|class|style|linkStyle)\b").is_match(statement) {
                if let Some(c) = re!(r"^style\s+(\S+)\s+(.+)$").captures(statement) {
                    let mut props: IndexMap<String, String> = IndexMap::new();
                    for part in c[2].split(',') {
                        let mut pieces = part.split(':');
                        let key = pieces.next().unwrap_or("").trim().to_owned();
                        let value = pieces.collect::<Vec<_>>().join(":").trim().to_owned();
                        props.insert(key, value);
                    }
                    for key in props.keys() {
                        if !ALLOWED_STYLE.contains(&key.as_str()) {
                            return Err(fail(codes::SWL_E_STYLE, key.clone(), Some(line_no)));
                        }
                    }
                    if let Some(target) = nodes.iter_mut().find(|n| n.id == c[1]) {
                        target.style = Some(props);
                    }
                }
                continue;
            }
            if let Some((new_edges, edge_nodes)) = parse_edge(statement, source_order, line_no) {
                if lane_keyword_mode {
                    for n in &edge_nodes {
                        if !nodes.iter().any(|x| x.id == n.id) {
                            return Err(fail(codes::SWL_E_LANE, n.id.clone(), Some(line_no)));
                        }
                    }
                } else if let Some(lane) = &current_lane {
                    for n in &edge_nodes {
                        let order = source_order;
                        source_order += 1;
                        add_node(
                            &mut nodes,
                            Node {
                                id: n.id.clone(),
                                label: n.label.clone(),
                                shape: n.shape,
                                lane_id: lane.clone(),
                                source_order: order,
                                span: span(line_no),
                                style: None,
                            },
                        )?;
                    }
                }
                for e in new_edges {
                    edges.push(e);
                    source_order += 1;
                }
                continue;
            }
            if let Some(n) = parse_quoted_node(statement).or_else(|| parse_node_shape(statement)) {
                let Some(lane) = &current_lane else {
                    return Err(fail(codes::SWL_E_LANE, n.id, Some(line_no)));
                };
                let order = source_order;
                source_order += 1;
                add_node(
                    &mut nodes,
                    Node {
                        id: n.id,
                        label: n.label,
                        shape: n.shape,
                        lane_id: lane.clone(),
                        source_order: order,
                        span: span(line_no),
                        style: None,
                    },
                )?;
                continue;
            }
            return Err(fail(codes::SWL_E_SYNTAX, statement, Some(line_no)));
        }
    }

    if !header_seen {
        return Err(fail(codes::SWL_E_HEADER, "missing header", None));
    }
    if lane_depth != 0 {
        return Err(fail(codes::SWL_E_END, "unclosed subgraph", None));
    }
    for e in &edges {
        if !nodes.iter().any(|n| n.id == e.source) || !nodes.iter().any(|n| n.id == e.target) {
            return Err(fail(
                codes::SWL_E_LANE,
                format!("{}-->{}", e.source, e.target),
                None,
            ));
        }
    }

    let lanes_with_nodes: Vec<Lane> = lanes
        .into_iter()
        .map(|lane| {
            let node_ids = nodes
                .iter()
                .filter(|n| n.lane_id == lane.id)
                .map(|n| n.id.clone())
                .collect();
            Lane { node_ids, ..lane }
        })
        .collect();

    let accessibility = if acc_title.as_deref().is_some_and(|t| !t.is_empty())
        || acc_descr.as_deref().is_some_and(|t| !t.is_empty())
    {
        Some(Accessibility {
            title: acc_title,
            description: acc_descr,
        })
    } else {
        None
    };
    Ok(Diagram {
        direction,
        lanes: lanes_with_nodes,
        nodes,
        edges,
        accessibility,
    })
}
