// Ported from sotola122/beautiful-mermaid src/parser.ts (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! Flowchart and state diagram parser: line-by-line regular expressions.

use indexmap::IndexMap;

use super::types::{
    Direction, EdgeStyle, LinkKey, MermaidEdge, MermaidGraph, MermaidNode, MermaidSubgraph,
    NodeShape, Props,
};
use crate::text::normalize_br_tags;

/// A thrown `Error` of the original (no diagnostic code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Source lines: trimmed, without blank lines and `%%` comments.
pub fn source_lines(text: &str) -> Vec<String> {
    text.split('\n')
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty() && !l.starts_with("%%"))
        .collect()
}

/// `parseMermaid`: flowchart or state diagram.
pub fn parse_mermaid(text: &str) -> Result<MermaidGraph, ParseError> {
    let lines = source_lines(text);
    let Some(header) = lines.first() else {
        return Err(ParseError("Empty mermaid diagram".to_owned()));
    };
    if re!(r"(?i)^stateDiagram(-v2)?\s*$").is_match(header) {
        return Ok(parse_state_diagram(&lines));
    }
    parse_flowchart(&lines)
}

fn empty_graph(direction: Direction) -> MermaidGraph {
    MermaidGraph {
        direction,
        nodes: IndexMap::new(),
        edges: Vec::new(),
        subgraphs: Vec::new(),
        class_defs: IndexMap::new(),
        class_assignments: IndexMap::new(),
        node_styles: IndexMap::new(),
        link_styles: IndexMap::new(),
    }
}

/// `parseStyleProps`.
fn parse_style_props(text: &str) -> Props {
    let cleaned = re!(r";\s*$").replace(text, "");
    let mut props = Props::new();
    for pair in cleaned.split(',') {
        if let Some(colon) = pair.find(':')
            && colon > 0
        {
            let key = pair[..colon].trim();
            let val = pair[colon + 1..].trim();
            if !key.is_empty() && !val.is_empty() {
                props.insert(key.to_owned(), val.to_owned());
            }
        }
    }
    props
}

/// `{ ...existing, ...props }`: existing keys keep their position, new keys are appended.
fn merge(target: &mut Props, props: Props) {
    for (k, v) in props {
        target.insert(k, v);
    }
}

/// `parseInt(s, 10)` on a piece of digits, `None` for NaN.
pub(crate) fn parse_int(text: &str) -> Option<i64> {
    let t = text.trim();
    let end = t
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+'))))
        .map_or(t.len(), |(i, _)| i);
    t[..end].parse().ok()
}

fn apply_link_style(graph: &mut MermaidGraph, caps: &regex::Captures<'_>) {
    let target = caps[1].trim();
    let props = parse_style_props(&caps[2]);
    if target == "default" {
        merge(
            graph.link_styles.entry(LinkKey::Default).or_default(),
            props,
        );
    } else {
        for piece in target.split(',') {
            if let Some(idx) = parse_int(piece) {
                merge(
                    graph.link_styles.entry(LinkKey::Index(idx)).or_default(),
                    props.clone(),
                );
            }
        }
    }
}

#[allow(clippy::expect_used, reason = "invariant: direction")]
fn parse_flowchart(lines: &[String]) -> Result<MermaidGraph, ParseError> {
    let Some(header) = re!(r"(?i)^(?:graph|flowchart)\s+(TD|TB|LR|BT|RL)\s*$").captures(&lines[0])
    else {
        return Err(ParseError(format!(
            "Invalid mermaid header: \"{}\". Expected \"graph TD\", \"flowchart LR\", \"stateDiagram-v2\", etc.",
            lines[0]
        )));
    };
    let direction = Direction::parse(&header[1]).expect("direction");
    let mut graph = empty_graph(direction);
    let mut stack: Vec<MermaidSubgraph> = Vec::new();

    for line in &lines[1..] {
        if let Some(c) = re!(r"^classDef\s+([A-Za-z0-9_]+)\s+(.+)$").captures(line) {
            graph
                .class_defs
                .insert(c[1].to_owned(), parse_style_props(&c[2]));
            continue;
        }
        if let Some(c) = re!(r"^class\s+([A-Za-z0-9_,-]+)\s+([A-Za-z0-9_]+)$").captures(line) {
            for id in c[1].split(',') {
                graph
                    .class_assignments
                    .insert(id.trim().to_owned(), c[2].to_owned());
            }
            continue;
        }
        if let Some(c) = re!(r"^style\s+([A-Za-z0-9_,-]+)\s+(.+)$").captures(line) {
            let props = parse_style_props(&c[2]);
            for id in c[1].split(',') {
                merge(
                    graph.node_styles.entry(id.trim().to_owned()).or_default(),
                    props.clone(),
                );
            }
            continue;
        }
        if let Some(c) = re!(r"^linkStyle\s+(default|[0-9,\s]+)\s+(.+)$").captures(line) {
            apply_link_style(&mut graph, &c);
            continue;
        }
        if let Some(c) = re!(r"(?i)^direction\s+(TD|TB|LR|BT|RL)\s*$").captures(line)
            && let Some(top) = stack.last_mut()
        {
            top.direction = Direction::parse(&c[1]);
            continue;
        }
        if let Some(c) = re!(r"^subgraph\s+(.+)$").captures(line) {
            let rest = c[1].trim();
            let (id, label) = if let Some(b) = re!(r"^([A-Za-z0-9_-]+)\s*\[(.+)\]$").captures(rest)
            {
                (b[1].to_owned(), normalize_br_tags(&b[2]))
            } else {
                let id = re!(r"\s+").replace_all(rest, "_").into_owned();
                let id = re!(r"[^A-Za-z0-9_]").replace_all(&id, "").into_owned();
                (id, normalize_br_tags(rest))
            };
            stack.push(MermaidSubgraph {
                id,
                label,
                node_ids: Vec::new(),
                children: Vec::new(),
                direction: None,
            });
            continue;
        }
        if line == "end" {
            if let Some(done) = stack.pop() {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(done),
                    None => graph.subgraphs.push(done),
                }
            }
            continue;
        }
        parse_edge_line(line, &mut graph, &mut stack);
    }
    Ok(graph)
}

#[allow(clippy::expect_used, reason = "invariant: direction")]
fn parse_state_diagram(lines: &[String]) -> MermaidGraph {
    let mut graph = empty_graph(Direction::Td);
    let mut stack: Vec<MermaidSubgraph> = Vec::new();
    let mut composite_ids: Vec<String> = Vec::new();
    let (mut start_count, mut end_count) = (0u32, 0u32);

    for line in &lines[1..] {
        if let Some(c) = re!(r"(?i)^direction\s+(TD|TB|LR|BT|RL)\s*$").captures(line) {
            let dir = Direction::parse(&c[1]).expect("direction");
            match stack.last_mut() {
                Some(top) => top.direction = Some(dir),
                None => graph.direction = dir,
            }
            continue;
        }
        if let Some(c) = re!(r"^linkStyle\s+(default|[0-9,\s]+)\s+(.+)$").captures(line) {
            apply_link_style(&mut graph, &c);
            continue;
        }
        if let Some(c) =
            re!(r#"^state\s+(?:"([^"]+)"\s+as\s+)?([A-Za-z0-9_\p{L}]+)\s*\{$"#).captures(line)
        {
            let id = c[2].to_owned();
            let label = c
                .get(1)
                .map_or_else(|| id.clone(), |m| m.as_str().to_owned());
            stack.push(MermaidSubgraph {
                id: id.clone(),
                label,
                node_ids: Vec::new(),
                children: Vec::new(),
                direction: None,
            });
            if !composite_ids.contains(&id) {
                composite_ids.push(id.clone());
            }
            graph.nodes.shift_remove(&id);
            continue;
        }
        if line == "}" {
            if let Some(done) = stack.pop() {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(done),
                    None => graph.subgraphs.push(done),
                }
            }
            continue;
        }
        if let Some(c) = re!(r#"^state\s+"([^"]+)"\s+as\s+([A-Za-z0-9_\p{L}]+)\s*$"#).captures(line)
        {
            register_state_node(
                &mut graph,
                &mut stack,
                MermaidNode {
                    id: c[2].to_owned(),
                    label: normalize_br_tags(&c[1]),
                    shape: NodeShape::Rounded,
                },
            );
            continue;
        }
        if let Some(c) = re!(
            r"^(\[\*\]|[A-Za-z0-9_\p{L}-]+)\s*(-->)\s*(\[\*\]|[A-Za-z0-9_\p{L}-]+)(?:\s*:\s*(.+))?$"
        )
        .captures(line)
        {
            let mut source = c[1].to_owned();
            let mut target = c[3].to_owned();
            let label = c
                .get(4)
                .map(|m| m.as_str().trim())
                .filter(|t| !t.is_empty())
                .map(normalize_br_tags);
            if source == "[*]" {
                start_count += 1;
                source = format!(
                    "_start{}",
                    if start_count > 1 {
                        start_count.to_string()
                    } else {
                        String::new()
                    }
                );
                register_state_node(
                    &mut graph,
                    &mut stack,
                    MermaidNode {
                        id: source.clone(),
                        label: String::new(),
                        shape: NodeShape::StateStart,
                    },
                );
            } else if !composite_ids.contains(&source) {
                ensure_state_node(&mut graph, &mut stack, &source);
            }
            if target == "[*]" {
                end_count += 1;
                target = format!(
                    "_end{}",
                    if end_count > 1 {
                        end_count.to_string()
                    } else {
                        String::new()
                    }
                );
                register_state_node(
                    &mut graph,
                    &mut stack,
                    MermaidNode {
                        id: target.clone(),
                        label: String::new(),
                        shape: NodeShape::StateEnd,
                    },
                );
            } else if !composite_ids.contains(&target) {
                ensure_state_node(&mut graph, &mut stack, &target);
            }
            graph.edges.push(MermaidEdge {
                source,
                target,
                label,
                style: EdgeStyle::Solid,
                has_arrow_start: false,
                has_arrow_end: true,
            });
            continue;
        }
        if let Some(c) = re!(r"^([A-Za-z0-9_\p{L}-]+)\s*:\s*(.+)$").captures(line) {
            register_state_node(
                &mut graph,
                &mut stack,
                MermaidNode {
                    id: c[1].to_owned(),
                    label: normalize_br_tags(c[2].trim()),
                    shape: NodeShape::Rounded,
                },
            );
        }
    }
    graph
}

fn track(stack: &mut [MermaidSubgraph], id: &str) {
    if let Some(top) = stack.last_mut()
        && !top.node_ids.iter().any(|n| n == id)
    {
        top.node_ids.push(id.to_owned());
    }
}

fn register_state_node(graph: &mut MermaidGraph, stack: &mut [MermaidSubgraph], node: MermaidNode) {
    let id = node.id.clone();
    graph.nodes.entry(id.clone()).or_insert(node);
    track(stack, &id);
}

fn ensure_state_node(graph: &mut MermaidGraph, stack: &mut [MermaidSubgraph], id: &str) {
    if graph.nodes.contains_key(id) {
        track(stack, id);
    } else {
        register_state_node(
            graph,
            stack,
            MermaidNode {
                id: id.to_owned(),
                label: id.to_owned(),
                shape: NodeShape::Rounded,
            },
        );
    }
}

// --- flowchart edge lines ----------------------------------------------------------------------

/// Node shape patterns, most specific delimiters first.
fn node_patterns() -> &'static [(regex::Regex, NodeShape)] {
    use std::sync::OnceLock;
    static PATTERNS: OnceLock<Vec<(regex::Regex, NodeShape)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let table: [(&str, NodeShape); 12] = [
            (
                r"^([A-Za-z0-9_-]+)\(\(\((.+?)\)\)\)",
                NodeShape::DoubleCircle,
            ),
            (r"^([A-Za-z0-9_-]+)\(\[(.+?)\]\)", NodeShape::Stadium),
            (r"^([A-Za-z0-9_-]+)\(\((.+?)\)\)", NodeShape::Circle),
            (r"^([A-Za-z0-9_-]+)\[\[(.+?)\]\]", NodeShape::Subroutine),
            (r"^([A-Za-z0-9_-]+)\[\((.+?)\)\]", NodeShape::Cylinder),
            (r"^([A-Za-z0-9_-]+)\[/(.+?)\\\]", NodeShape::Trapezoid),
            (r"^([A-Za-z0-9_-]+)\[\\(.+?)/\]", NodeShape::TrapezoidAlt),
            (r"^([A-Za-z0-9_-]+)>(.+?)\]", NodeShape::Asymmetric),
            (r"^([A-Za-z0-9_-]+)\{\{(.+?)\}\}", NodeShape::Hexagon),
            (r"^([A-Za-z0-9_-]+)\[(.+?)\]", NodeShape::Rectangle),
            (r"^([A-Za-z0-9_-]+)\((.+?)\)", NodeShape::Rounded),
            (r"^([A-Za-z0-9_-]+)\{(.+?)\}", NodeShape::Diamond),
        ];
        table
            .into_iter()
            .map(|(p, s)| (puzzle_dsl_core::static_regex(p), s))
            .collect()
    })
}

fn parse_edge_line(line: &str, graph: &mut MermaidGraph, stack: &mut [MermaidSubgraph]) {
    let mut remaining = line.trim().to_owned();
    let Some(first) = consume_node_group(&remaining, graph, stack) else {
        return;
    };
    if first.0.is_empty() {
        return;
    }
    first.1.trim().clone_into(&mut remaining);
    let mut prev_ids = first.0;

    while !remaining.is_empty() {
        let (has_arrow_start, style, has_arrow_end, edge_label);
        let arrow = re!(r"^(<)?(-->|-.->|==>|---|-\.-|===)(?:\|([^|]*)\|)?")
            .captures(&remaining)
            .map(|c| {
                (
                    c.get(1).is_some(),
                    c[2].to_owned(),
                    c.get(3).map(|m| m.as_str().trim().to_owned()),
                    c[0].len(),
                )
            });
        if let Some((start, op, label, consumed)) = arrow {
            has_arrow_start = start;
            edge_label = label
                .filter(|t| !t.is_empty())
                .map(|t| normalize_br_tags(&t));
            remaining = remaining[consumed..].trim().to_owned();
            style = arrow_style_from_op(&op);
            has_arrow_end = op.ends_with('>');
        } else if let Some((start, open, raw, close, consumed)) =
            re!(r"^(<)?(--|-\.|==)\s+(.+?)\s+(-->|---|\.->|-\.-|==>|===)")
                .captures(&remaining)
                .map(|c| {
                    (
                        c.get(1).is_some(),
                        c[2].to_owned(),
                        c[3].trim().to_owned(),
                        c[4].to_owned(),
                        c[0].len(),
                    )
                })
        {
            has_arrow_start = start;
            edge_label = (!raw.is_empty()).then(|| normalize_br_tags(&raw));
            remaining = remaining[consumed..].trim().to_owned();
            style = text_arrow_style(&open, &close);
            has_arrow_end = close.ends_with('>');
        } else {
            break;
        }

        let Some(next) = consume_node_group(&remaining, graph, stack) else {
            break;
        };
        if next.0.is_empty() {
            break;
        }
        next.1.trim().clone_into(&mut remaining);
        for source in &prev_ids {
            for target in &next.0 {
                graph.edges.push(MermaidEdge {
                    source: source.clone(),
                    target: target.clone(),
                    label: edge_label.clone(),
                    style,
                    has_arrow_start,
                    has_arrow_end,
                });
            }
        }
        prev_ids = next.0;
    }
}

/// Nodes separated by `&`: the ids and the rest of the text.
fn consume_node_group(
    text: &str,
    graph: &mut MermaidGraph,
    stack: &mut [MermaidSubgraph],
) -> Option<(Vec<String>, String)> {
    let first = consume_node(text, graph, stack)?;
    let mut ids = vec![first.0];
    let mut remaining = first.1.trim().to_owned();
    while remaining.starts_with('&') {
        remaining = remaining[1..].trim().to_owned();
        let Some(next) = consume_node(&remaining, graph, stack) else {
            break;
        };
        ids.push(next.0);
        next.1.trim().clone_into(&mut remaining);
    }
    Some((ids, remaining))
}

fn consume_node(
    text: &str,
    graph: &mut MermaidGraph,
    stack: &mut [MermaidSubgraph],
) -> Option<(String, String)> {
    let mut id: Option<String> = None;
    let mut remaining = text.to_owned();

    for (regex, shape) in node_patterns() {
        if let Some(c) = regex.captures(text) {
            let node_id = c[1].to_owned();
            let label = normalize_br_tags(&c[2]);
            register_node(
                graph,
                stack,
                MermaidNode {
                    id: node_id.clone(),
                    label,
                    shape: *shape,
                },
            );
            text[c[0].len()..].clone_into(&mut remaining);
            id = Some(node_id);
            break;
        }
    }

    if id.is_none()
        && let Some(c) = re!(r"^([A-Za-z0-9_-]+)").captures(text)
    {
        let node_id = c[1].to_owned();
        if !graph.nodes.contains_key(&node_id) {
            register_node(
                graph,
                stack,
                MermaidNode {
                    id: node_id.clone(),
                    label: node_id.clone(),
                    shape: NodeShape::Rectangle,
                },
            );
        }
        text[c[0].len()..].clone_into(&mut remaining);
        id = Some(node_id);
    }

    let id = id?;
    let class = re!(r"^:::([A-Za-z0-9_][A-Za-z0-9_-]*)")
        .captures(&remaining)
        .map(|c| (c[1].to_owned(), c[0].len()));
    if let Some((name, consumed)) = class {
        graph.class_assignments.insert(id.clone(), name);
        remaining.drain(..consumed);
    }
    Some((id, remaining))
}

fn register_node(graph: &mut MermaidGraph, stack: &mut [MermaidSubgraph], node: MermaidNode) {
    let id = node.id.clone();
    graph.nodes.entry(id.clone()).or_insert(node);
    track(stack, &id);
}

fn arrow_style_from_op(op: &str) -> EdgeStyle {
    match op {
        "-.->" | "-.-" => EdgeStyle::Dotted,
        "==>" | "===" => EdgeStyle::Thick,
        _ => EdgeStyle::Solid,
    }
}

fn text_arrow_style(open: &str, close: &str) -> EdgeStyle {
    if open == "-." || close == ".->" || close == "-.-" {
        EdgeStyle::Dotted
    } else if open == "==" || close == "==>" || close == "===" {
        EdgeStyle::Thick
    } else {
        EdgeStyle::Solid
    }
}
