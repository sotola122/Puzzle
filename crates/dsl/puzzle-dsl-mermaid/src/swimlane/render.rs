// Ported from sotola122/beautiful-mermaid src/swimlane/renderer.ts (MIT, Copyright (c) 2026
// Craft Docs; fork maintained by sotola122).

use puzzle_dsl_core::{Color, escape_xml_apos, js_number, svg_id};

use super::types::{
    Accessibility, Direction, EdgeKind, PositionedLane, PositionedNode, Rect, RoutedEdge, Shape,
    SwimlaneLayout,
};
use crate::RenderStyle;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_GROUP_HEADER, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_GROUP_HEADER,
    FONT_WEIGHT_NODE_LABEL, measure_multiline, render_multiline_text,
    render_multiline_text_with_background,
};
use crate::theme::{style_block, svg_open_tag};

const STROKE_OUTER: f64 = 1.0;
const STROKE_INNER: f64 = 0.75;
const STROKE_CONNECTOR: f64 = 1.0;

fn n(x: f64) -> String {
    js_number(x)
}

fn esc(text: &str) -> String {
    escape_xml_apos(text)
}

fn lane_fill(style: &RenderStyle, index: usize) -> Color {
    let theme = &style.swimlane;
    if index % 2 == 1 {
        return theme
            .alternate_lane_background
            .unwrap_or_else(|| style.theme.fg.mix_percent(style.theme.bg, 4.0));
    }
    theme.lane_background.unwrap_or(style.theme.group_fill)
}

fn node_shape(style: &RenderStyle, node: &PositionedNode) -> String {
    let Rect {
        x,
        y,
        width,
        height,
    } = node.box_;
    let pick = |key: &str, default: String| {
        esc(&node
            .node
            .style
            .as_ref()
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or(default))
    };
    let fill = pick("fill", style.theme.node_fill.to_hex());
    let stroke = pick("stroke", style.theme.node_stroke.to_hex());
    let sw = pick("stroke-width", n(STROKE_INNER));
    match node.node.shape {
        Shape::Diamond => {
            let cx = x + width / 2.0;
            let cy = y + height / 2.0;
            format!(
                "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" />",
                n(cx),
                n(y),
                n(x + width),
                n(cy),
                n(cx),
                n(y + height),
                n(x),
                n(cy)
            )
        }
        Shape::Circle => {
            let r = width.min(height) / 2.0;
            format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" />",
                n(x + width / 2.0),
                n(y + height / 2.0),
                n(r)
            )
        }
        Shape::Stadium => format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" />",
            n(x),
            n(y),
            n(width),
            n(height),
            n(height / 2.0),
            n(height / 2.0)
        ),
        Shape::Rounded => format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" ry=\"6\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" />",
            n(x),
            n(y),
            n(width),
            n(height)
        ),
        Shape::Rectangle => format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" />",
            n(x),
            n(y),
            n(width),
            n(height)
        ),
    }
}

fn union_box(lanes: &[PositionedLane]) -> Option<Rect> {
    if lanes.is_empty() {
        return None;
    }
    let x = lanes.iter().map(|l| l.box_.x).fold(f64::INFINITY, f64::min);
    let y = lanes.iter().map(|l| l.box_.y).fold(f64::INFINITY, f64::min);
    let right = lanes
        .iter()
        .map(|l| l.box_.x + l.box_.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = lanes
        .iter()
        .map(|l| l.box_.y + l.box_.height)
        .fold(f64::NEG_INFINITY, f64::max);
    Some(Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

fn arrow_defs(style: &RenderStyle, marker_id: &str) -> String {
    let (w, h) = (8.0, 5.0);
    let arrow = style.theme.arrow;
    format!(
        "<defs><marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"{}\" refY=\"{}\" orient=\"auto\"><polygon points=\"0 0, {} {}, 0 {}\" fill=\"{arrow}\" stroke=\"{arrow}\" stroke-width=\"0.75\" stroke-linejoin=\"round\" /></marker></defs>",
        esc(marker_id),
        n(w),
        n(h),
        n(w - 1.0),
        n(h / 2.0),
        n(w),
        n(h / 2.0),
        n(h)
    )
}

/// `edgeLabelBounds`: the background rectangle painted behind an edge label.
pub fn edge_label_bounds(edge: &RoutedEdge) -> Option<Rect> {
    let label = edge.edge.label.as_deref().filter(|l| !l.is_empty())?;
    let metrics = measure_multiline(label, FONT_SIZE_EDGE_LABEL, 500.0);
    let center = if let Some(b) = &edge.label_box {
        (b.x + b.width / 2.0, b.y + b.height / 2.0)
    } else {
        let p = edge.points.get(edge.points.len() / 2)?;
        (p.x, p.y)
    };
    Some(Rect {
        x: center.0 - f64::midpoint(metrics.width, 16.0),
        y: center.1 - f64::midpoint(metrics.height, 16.0),
        width: metrics.width + 16.0,
        height: metrics.height + 16.0,
    })
}

/// `renderSwimlaneSvg`.
pub fn render_swimlane_svg(
    layout: &SwimlaneLayout,
    style: &RenderStyle,
    accessibility: Option<&Accessibility>,
) -> String {
    let theme = &style.theme;
    let marker_id = svg_id(&style.id_prefix, "swl-arrow");
    let title = accessibility
        .and_then(|a| a.title.as_deref())
        .filter(|t| !t.is_empty());
    let desc = accessibility
        .and_then(|a| a.description.as_deref())
        .filter(|t| !t.is_empty());
    let sw = &style.swimlane;
    let lane_border = sw.lane_border.unwrap_or(theme.node_stroke);
    let separator = sw.lane_separator.unwrap_or(lane_border);
    let header_fill = sw.lane_header_background.unwrap_or(theme.group_hdr);
    let header_text = sw.lane_header_text.unwrap_or(theme.text);
    let open = svg_open_tag(
        &n(layout.width),
        &n(layout.height),
        theme,
        style.transparent,
    )
    .replacen(
        "<svg ",
        "<svg role=\"img\" data-diagram-type=\"swimlane\" ",
        1,
    );
    let mut parts: Vec<String> = vec![
        open,
        style_block(&style.font, None),
        arrow_defs(style, &marker_id),
    ];
    if let Some(t) = title {
        parts.push(format!("<title>{}</title>", esc(t)));
    }
    if let Some(d) = desc {
        parts.push(format!("<desc>{}</desc>", esc(d)));
    }

    if let Some(b) = union_box(&layout.lanes) {
        parts.push(format!(
            "<rect class=\"swimlane-frame\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{lane_border}\" stroke-width=\"{}\" />",
            n(b.x), n(b.y), n(b.width), n(b.height), n(STROKE_OUTER)
        ));
    }

    for (index, lane) in layout.lanes.iter().enumerate() {
        parts.push(format!(
            "<g data-lane-id=\"{}\" class=\"swimlane-lane\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"none\" />",
            esc(&lane.lane.id), n(lane.box_.x), n(lane.box_.y), n(lane.box_.width), n(lane.box_.height),
            lane_fill(style, index)
        ));
        parts.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{header_fill}\" />",
            n(lane.header_box.x),
            n(lane.header_box.y),
            n(lane.header_box.width),
            n(lane.header_box.height)
        ));
        parts.push(render_multiline_text(
            &lane.lane.label,
            lane.header_box.x + 12.0,
            lane.header_box.y + lane.header_box.height / 2.0,
            FONT_SIZE_GROUP_HEADER,
            &format!(
                "font-size=\"{}\" font-weight=\"{}\" fill=\"{header_text}\"",
                n(FONT_SIZE_GROUP_HEADER),
                n(FONT_WEIGHT_GROUP_HEADER)
            ),
        ));
        parts.push("</g>".to_owned());
        if index > 0 {
            if matches!(layout.direction, Direction::Lr | Direction::Rl) {
                parts.push(format!(
                    "<line class=\"swimlane-separator\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{separator}\" stroke-width=\"{}\" />",
                    n(lane.box_.x), n(lane.box_.y), n(lane.box_.x), n(lane.box_.y + lane.box_.height), n(STROKE_OUTER)
                ));
            } else {
                parts.push(format!(
                    "<line class=\"swimlane-separator\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{separator}\" stroke-width=\"{}\" />",
                    n(lane.box_.x), n(lane.box_.y), n(lane.box_.x + lane.box_.width), n(lane.box_.y), n(STROKE_OUTER)
                ));
            }
        }
    }

    for edge in &layout.edges {
        if edge.points.len() < 2 {
            continue;
        }
        let d = edge
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{} {} {}", if i == 0 { "M" } else { "L" }, n(p.x), n(p.y)))
            .collect::<Vec<_>>()
            .join(" ");
        let dash = if edge.edge.kind == EdgeKind::Dotted {
            " stroke-dasharray=\"4 4\""
        } else {
            ""
        };
        let width = if edge.edge.kind == EdgeKind::Thick {
            STROKE_CONNECTOR * 2.0
        } else {
            STROKE_CONNECTOR
        };
        let marker = if edge.edge.kind == EdgeKind::None {
            String::new()
        } else {
            format!(" marker-end=\"url(#{})\"", esc(&marker_id))
        };
        parts.push(format!(
            "<path class=\"edge\" data-edge-id=\"{}\" data-from=\"{}\" data-to=\"{}\" d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash}{marker}/>",
            esc(&edge.edge.id), esc(&edge.edge.source), esc(&edge.edge.target), theme.line, n(width)
        ));
        if let Some(label) = edge.edge.label.as_deref().filter(|l| !l.is_empty()) {
            let weight = 500.0;
            let metrics = measure_multiline(label, FONT_SIZE_EDGE_LABEL, weight);
            let mid = if let Some(b) = &edge.label_box {
                (b.x + b.width / 2.0, b.y + b.height / 2.0)
            } else {
                let p = edge.points[edge.points.len() / 2];
                (p.x, p.y)
            };
            parts.push(format!(
                "<g class=\"edge-label\" data-from=\"{}\" data-to=\"{}\" data-label=\"{}\">",
                esc(&edge.edge.source),
                esc(&edge.edge.target),
                esc(label)
            ));
            parts.push(render_multiline_text_with_background(
                label,
                mid.0,
                mid.1,
                metrics.width,
                metrics.height,
                FONT_SIZE_EDGE_LABEL,
                8.0,
                &format!(
                    "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"",
                    n(FONT_SIZE_EDGE_LABEL),
                    n(weight),
                    theme.text
                ),
                &format!(
                    "rx=\"2\" ry=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"",
                    theme.bg, theme.inner_stroke
                ),
            ));
            parts.push("</g>".to_owned());
        }
    }

    for node in &layout.nodes {
        let text_fill = esc(&node
            .node
            .style
            .as_ref()
            .and_then(|s| s.get("color"))
            .cloned()
            .unwrap_or_else(|| theme.text.to_hex()));
        parts.push(format!(
            "<g data-node-id=\"{}\" class=\"node\" data-id=\"{}\" data-label=\"{}\" data-shape=\"{}\">",
            esc(&node.node.id), esc(&node.node.id), esc(&node.node.label), node.node.shape.as_str()
        ));
        parts.push(node_shape(style, node));
        let text = if node.node.label.is_empty() {
            &node.node.id
        } else {
            &node.node.label
        };
        parts.push(render_multiline_text(
            text,
            node.box_.x + node.box_.width / 2.0,
            node.box_.y + node.box_.height / 2.0,
            FONT_SIZE_NODE_LABEL,
            &format!(
                "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{text_fill}\"",
                n(FONT_SIZE_NODE_LABEL),
                n(FONT_WEIGHT_NODE_LABEL)
            ),
        ));
        parts.push("</g>".to_owned());
    }
    parts.push("</svg>".to_owned());
    parts.join("")
}
