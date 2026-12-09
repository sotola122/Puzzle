// Ported from sotola122/beautiful-mermaid src/renderer.ts (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! SVG of a positioned flowchart or state diagram.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use puzzle_dsl_core::{js_number, svg_id};

use super::types::{
    EdgeStyle, NodeShape, Point, PositionedEdge, PositionedGraph, PositionedGroup, PositionedNode,
};
use crate::RenderStyle;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_GROUP_HEADER, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL,
    FONT_WEIGHT_GROUP_HEADER, FONT_WEIGHT_NODE_LABEL, measure_multiline, render_multiline_text,
    render_multiline_text_with_background,
};
use crate::theme::{Theme, escape_attr, style_block, svg_open_tag};

const STROKE_OUTER: f64 = 1.0;
const STROKE_INNER: f64 = 0.75;
const STROKE_CONNECTOR: f64 = 1.0;
const ARROW_W: f64 = 8.0;
const ARROW_H: f64 = 5.0;

struct Ctx<'a> {
    theme: &'a Theme,
    prefix: &'a str,
}

impl Ctx<'_> {
    fn id(&self, suffix: &str) -> String {
        svg_id(self.prefix, suffix)
    }
}

/// `renderSvg`.
#[allow(clippy::vec_init_then_push)]
pub fn render_svg(graph: &PositionedGraph, style: &RenderStyle) -> String {
    let theme = &style.theme;
    let ctx = Ctx {
        theme,
        prefix: &style.id_prefix,
    };
    let mut parts: Vec<String> = Vec::new();
    parts.push(svg_open_tag(
        &js_number(graph.width),
        &js_number(graph.height),
        theme,
        style.transparent,
    ));
    parts.push(style_block(&style.font, None));
    parts.push("<defs>".to_owned());
    parts.push(arrow_marker_defs(&ctx));
    let mut custom_colors: BTreeSet<&str> = BTreeSet::new();
    let mut ordered: Vec<&str> = Vec::new();
    for edge in &graph.edges {
        if let Some(stroke) = edge.inline_style.as_ref().and_then(|s| s.get("stroke"))
            && !stroke.is_empty()
            && custom_colors.insert(stroke.as_str())
        {
            ordered.push(stroke.as_str());
        }
    }
    for color in ordered {
        parts.push(arrow_marker_defs_for_color(&ctx, color));
    }
    parts.push("</defs>".to_owned());

    for group in &graph.groups {
        parts.push(render_group(&ctx, group));
    }
    for edge in &graph.edges {
        parts.push(render_edge(&ctx, edge));
    }
    for edge in &graph.edges {
        if edge.label.as_deref().is_some_and(|l| !l.is_empty()) {
            parts.push(render_edge_label(&ctx, edge));
        }
    }
    for node in &graph.nodes {
        parts.push(render_node(&ctx, node));
    }
    parts.push("</svg>".to_owned());
    parts.join("\n")
}

fn arrow_marker_defs(ctx: &Ctx<'_>) -> String {
    let (w, h) = (ARROW_W, ARROW_H);
    let arrow = ctx.theme.arrow.to_hex();
    let arrow_style = format!(
        "fill=\"{arrow}\" stroke=\"{arrow}\" stroke-width=\"0.75\" stroke-linejoin=\"round\""
    );
    let ref_x = w - 1.0;
    format!(
        "  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"{}\" refY=\"{}\" orient=\"auto\">\n    <polygon points=\"0 0, {} {}, 0 {}\" {arrow_style} />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"1\" refY=\"{}\" orient=\"auto-start-reverse\">\n    <polygon points=\"{} 0, 0 {}, {} {}\" {arrow_style} />\n  </marker>",
        ctx.id("arrowhead"),
        js_number(w),
        js_number(h),
        js_number(ref_x),
        js_number(h / 2.0),
        js_number(w),
        js_number(h / 2.0),
        js_number(h),
        ctx.id("arrowhead-start"),
        js_number(w),
        js_number(h),
        js_number(h / 2.0),
        js_number(w),
        js_number(h / 2.0),
        js_number(w),
        js_number(h),
    )
}

/// `markerSuffix`: every non-alphanumeric character becomes its hex code.
fn marker_suffix(color: &str) -> String {
    let mut out = String::new();
    for c in color.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else {
            // `charCodeAt(0)`: UTF-16 code unit
            let mut buf = [0u16; 2];
            let _ = write!(out, "{:x}", c.encode_utf16(&mut buf)[0]);
        }
    }
    out
}

fn arrow_marker_defs_for_color(ctx: &Ctx<'_>, color: &str) -> String {
    let (w, h) = (ARROW_W, ARROW_H);
    let escaped = escape_attr(color);
    let arrow_style = format!(
        "fill=\"{escaped}\" stroke=\"{escaped}\" stroke-width=\"0.75\" stroke-linejoin=\"round\""
    );
    let ref_x = w - 1.0;
    let suffix = marker_suffix(color);
    format!(
        "  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"{}\" refY=\"{}\" orient=\"auto\">\n    <polygon points=\"0 0, {} {}, 0 {}\" {arrow_style} />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"1\" refY=\"{}\" orient=\"auto-start-reverse\">\n    <polygon points=\"{} 0, 0 {}, {} {}\" {arrow_style} />\n  </marker>",
        ctx.id(&format!("arrowhead-{suffix}")),
        js_number(w),
        js_number(h),
        js_number(ref_x),
        js_number(h / 2.0),
        js_number(w),
        js_number(h / 2.0),
        js_number(h),
        ctx.id(&format!("arrowhead-start-{suffix}")),
        js_number(w),
        js_number(h),
        js_number(h / 2.0),
        js_number(w),
        js_number(h / 2.0),
        js_number(w),
        js_number(h),
    )
}

fn render_group(ctx: &Ctx<'_>, group: &PositionedGroup) -> String {
    let header_height = FONT_SIZE_GROUP_HEADER + 16.0;
    let theme = ctx.theme;
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "<g class=\"subgraph\" data-id=\"{}\" data-label=\"{}\">",
        escape_attr(&group.id),
        escape_attr(&group.label)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        js_number(group.x),
        js_number(group.y),
        js_number(group.width),
        js_number(group.height),
        theme.group_fill,
        theme.node_stroke,
        js_number(STROKE_OUTER)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        js_number(group.x),
        js_number(group.y),
        js_number(group.width),
        js_number(header_height),
        theme.group_hdr,
        theme.node_stroke,
        js_number(STROKE_OUTER)
    ));
    parts.push(format!(
        "  {}",
        render_multiline_text(
            &group.label,
            group.x + 12.0,
            group.y + header_height / 2.0,
            FONT_SIZE_GROUP_HEADER,
            &format!(
                "font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"",
                js_number(FONT_SIZE_GROUP_HEADER),
                js_number(FONT_WEIGHT_GROUP_HEADER),
                theme.text_sec
            ),
        )
    ));
    for child in &group.children {
        parts.push(render_group(ctx, child));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn points_attr(points: &[Point]) -> String {
    points
        .iter()
        .map(|p| format!("{},{}", js_number(p.x), js_number(p.y)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_edge(ctx: &Ctx<'_>, edge: &PositionedEdge) -> String {
    if edge.points.len() < 2 {
        return String::new();
    }
    let path = points_attr(&edge.points);
    let dash = if edge.style == EdgeStyle::Dotted {
        " stroke-dasharray=\"4 4\""
    } else {
        ""
    };
    let base_width = if edge.style == EdgeStyle::Thick {
        STROKE_CONNECTOR * 2.0
    } else {
        STROKE_CONNECTOR
    };
    let inline = edge.inline_style.as_ref();
    let stroke_override = inline
        .and_then(|s| s.get("stroke"))
        .filter(|s| !s.is_empty());
    let stroke = match stroke_override {
        Some(s) => escape_attr(s),
        None => ctx.theme.line.to_hex(),
    };
    let stroke_width = escape_attr(
        &inline
            .and_then(|s| s.get("stroke-width"))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| js_number(base_width)),
    );

    let suffix = stroke_override.map_or(String::new(), |s| format!("-{}", marker_suffix(s)));
    let mut markers = String::new();
    if edge.has_arrow_end {
        let _ = write!(
            markers,
            " marker-end=\"url(#{})\"",
            ctx.id(&format!("arrowhead{suffix}"))
        );
    }
    if edge.has_arrow_start {
        let _ = write!(
            markers,
            " marker-start=\"url(#{})\"",
            ctx.id(&format!("arrowhead-start{suffix}"))
        );
    }

    let mut data = vec![
        "class=\"edge\"".to_owned(),
        format!("data-from=\"{}\"", escape_attr(&edge.source)),
        format!("data-to=\"{}\"", escape_attr(&edge.target)),
        format!("data-style=\"{}\"", edge.style.as_str()),
        format!("data-arrow-start=\"{}\"", edge.has_arrow_start),
        format!("data-arrow-end=\"{}\"", edge.has_arrow_end),
    ];
    if let Some(label) = edge.label.as_deref().filter(|l| !l.is_empty()) {
        data.push(format!("data-label=\"{}\"", escape_attr(label)));
    }
    format!(
        "<polyline {} points=\"{path}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"{dash}{markers} />",
        data.join(" ")
    )
}

fn dist(a: Point, b: Point) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

fn edge_midpoint(points: &[Point]) -> Point {
    if points.is_empty() {
        return Point { x: 0.0, y: 0.0 };
    }
    if points.len() == 1 {
        return points[0];
    }
    let mut total = 0.0;
    for i in 1..points.len() {
        total += dist(points[i - 1], points[i]);
    }
    let mut remaining = total / 2.0;
    for i in 1..points.len() {
        let seg_len = dist(points[i - 1], points[i]);
        if remaining <= seg_len {
            let t = remaining / seg_len;
            return Point {
                x: points[i - 1].x + t * (points[i].x - points[i - 1].x),
                y: points[i - 1].y + t * (points[i].y - points[i - 1].y),
            };
        }
        remaining -= seg_len;
    }
    points[points.len() - 1]
}

fn render_edge_label(ctx: &Ctx<'_>, edge: &PositionedEdge) -> String {
    let mid = edge
        .label_position
        .unwrap_or_else(|| edge_midpoint(&edge.points));
    let label = edge.label.as_deref().unwrap_or("");
    let padding = 8.0;
    let metrics = measure_multiline(label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
    let content = render_multiline_text_with_background(
        label,
        mid.x,
        mid.y,
        metrics.width,
        metrics.height,
        FONT_SIZE_EDGE_LABEL,
        padding,
        &format!(
            "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"",
            js_number(FONT_SIZE_EDGE_LABEL),
            js_number(FONT_WEIGHT_EDGE_LABEL),
            ctx.theme.text_sec
        ),
        &format!(
            "rx=\"2\" ry=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"",
            ctx.theme.bg, ctx.theme.inner_stroke
        ),
    );
    format!(
        "<g class=\"edge-label\" data-from=\"{}\" data-to=\"{}\" data-label=\"{}\">\n  {}\n</g>",
        escape_attr(&edge.source),
        escape_attr(&edge.target),
        escape_attr(label),
        content.replace('\n', "\n  ")
    )
}

fn render_node(ctx: &Ctx<'_>, node: &PositionedNode) -> String {
    let shape = render_node_shape(ctx, node);
    let label = render_node_label(ctx, node);
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "<g class=\"node\" data-id=\"{}\" data-label=\"{}\" data-shape=\"{}\">",
        escape_attr(&node.id),
        escape_attr(&node.label),
        node.shape.as_str()
    ));
    parts.push(format!("  {}", shape.replace('\n', "\n  ")));
    if !label.is_empty() {
        parts.push(format!("  {}", label.replace('\n', "\n  ")));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

struct Paint {
    fill: String,
    stroke: String,
    sw: String,
}

fn render_node_shape(ctx: &Ctx<'_>, node: &PositionedNode) -> String {
    let inline = node.inline_style.as_ref();
    let pick = |key: &str, default: String| {
        escape_attr(
            &inline
                .and_then(|s| s.get(key))
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or(default),
        )
    };
    let paint = Paint {
        fill: pick("fill", ctx.theme.node_fill.to_hex()),
        stroke: pick("stroke", ctx.theme.node_stroke.to_hex()),
        sw: pick("stroke-width", js_number(STROKE_INNER)),
    };
    let (x, y, w, h) = (node.x, node.y, node.width, node.height);
    match node.shape {
        NodeShape::Diamond => diamond(x, y, w, h, &paint),
        NodeShape::Rounded => rect(x, y, w, h, 6.0, &paint),
        NodeShape::Stadium => rect(x, y, w, h, h / 2.0, &paint),
        NodeShape::Circle => circle(x, y, w, h, &paint),
        NodeShape::Subroutine => subroutine(x, y, w, h, &paint),
        NodeShape::DoubleCircle => double_circle(x, y, w, h, &paint),
        NodeShape::Hexagon => hexagon(x, y, w, h, &paint),
        NodeShape::Cylinder => cylinder(x, y, w, h, &paint),
        NodeShape::Asymmetric => asymmetric(x, y, w, h, &paint),
        NodeShape::Trapezoid => trapezoid(x, y, w, h, &paint),
        NodeShape::TrapezoidAlt => trapezoid_alt(x, y, w, h, &paint),
        NodeShape::StateStart => state_start(ctx, x, y, w, h),
        NodeShape::StateEnd => state_end(ctx, x, y, w, h),
        NodeShape::Rectangle => rect(x, y, w, h, 0.0, &paint),
    }
}

fn n(x: f64) -> String {
    js_number(x)
}

fn rect(x: f64, y: f64, w: f64, h: f64, r: f64, p: &Paint) -> String {
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(y),
        n(w),
        n(h),
        n(r),
        n(r),
        p.fill,
        p.stroke,
        p.sw
    )
}

fn circle(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let r = w.min(h) / 2.0;
    format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(cx),
        n(cy),
        n(r),
        p.fill,
        p.stroke,
        p.sw
    )
}

fn polygon(points: &[(f64, f64)], p: &Paint) -> String {
    let pts = points
        .iter()
        .map(|(a, b)| format!("{},{}", n(*a), n(*b)))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "<polygon points=\"{pts}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        p.fill, p.stroke, p.sw
    )
}

fn diamond(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (hw, hh) = (w / 2.0, h / 2.0);
    polygon(
        &[(cx, cy - hh), (cx + hw, cy), (cx, cy + hh), (cx - hw, cy)],
        p,
    )
}

fn subroutine(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let inset = 8.0;
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(y),
        n(w),
        n(h),
        p.fill,
        p.stroke,
        p.sw,
        n(x + inset),
        n(y),
        n(x + inset),
        n(y + h),
        p.stroke,
        p.sw,
        n(x + w - inset),
        n(y),
        n(x + w - inset),
        n(y + h),
        p.stroke,
        p.sw
    )
}

fn double_circle(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let outer = w.min(h) / 2.0;
    let inner = outer - 5.0;
    format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(cx),
        n(cy),
        n(outer),
        p.fill,
        p.stroke,
        p.sw,
        n(cx),
        n(cy),
        n(inner),
        p.fill,
        p.stroke,
        p.sw
    )
}

fn hexagon(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let inset = h / 4.0;
    polygon(
        &[
            (x + inset, y),
            (x + w - inset, y),
            (x + w, y + h / 2.0),
            (x + w - inset, y + h),
            (x + inset, y + h),
            (x, y + h / 2.0),
        ],
        p,
    )
}

fn cylinder(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let ry = 7.0;
    let cx = x + w / 2.0;
    let body_top = y + ry;
    let body_h = h - 2.0 * ry;
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"none\" />\n<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(body_top),
        n(w),
        n(body_h),
        p.fill,
        n(x),
        n(body_top),
        n(x),
        n(body_top + body_h),
        p.stroke,
        p.sw,
        n(x + w),
        n(body_top),
        n(x + w),
        n(body_top + body_h),
        p.stroke,
        p.sw,
        n(cx),
        n(y + h - ry),
        n(w / 2.0),
        n(ry),
        p.fill,
        p.stroke,
        p.sw,
        n(cx),
        n(body_top),
        n(w / 2.0),
        n(ry),
        p.fill,
        p.stroke,
        p.sw
    )
}

fn asymmetric(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let indent = 12.0;
    polygon(
        &[
            (x + indent, y),
            (x + w, y),
            (x + w, y + h),
            (x + indent, y + h),
            (x, y + h / 2.0),
        ],
        p,
    )
}

fn trapezoid(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let inset = w * 0.15;
    polygon(
        &[
            (x + inset, y),
            (x + w - inset, y),
            (x + w, y + h),
            (x, y + h),
        ],
        p,
    )
}

fn trapezoid_alt(x: f64, y: f64, w: f64, h: f64, p: &Paint) -> String {
    let inset = w * 0.15;
    polygon(
        &[
            (x, y),
            (x + w, y),
            (x + w - inset, y + h),
            (x + inset, y + h),
        ],
        p,
    )
}

fn state_start(ctx: &Ctx<'_>, x: f64, y: f64, w: f64, h: f64) -> String {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let r = w.min(h) / 2.0 - 2.0;
    format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"none\" />",
        n(cx),
        n(cy),
        n(r),
        ctx.theme.text
    )
}

fn state_end(ctx: &Ctx<'_>, x: f64, y: f64, w: f64, h: f64) -> String {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let outer = w.min(h) / 2.0 - 2.0;
    let inner = outer - 4.0;
    format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" />\n<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"none\" />",
        n(cx),
        n(cy),
        n(outer),
        ctx.theme.text,
        n(STROKE_INNER * 2.0),
        n(cx),
        n(cy),
        n(inner),
        ctx.theme.text
    )
}

fn render_node_label(ctx: &Ctx<'_>, node: &PositionedNode) -> String {
    if matches!(node.shape, NodeShape::StateStart | NodeShape::StateEnd) && node.label.is_empty() {
        return String::new();
    }
    let cx = node.x + node.width / 2.0;
    let cy = node.y + node.height / 2.0;
    let text_color = escape_attr(
        &node
            .inline_style
            .as_ref()
            .and_then(|s| s.get("color"))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| ctx.theme.text.to_hex()),
    );
    render_multiline_text(
        &node.label,
        cx,
        cy,
        FONT_SIZE_NODE_LABEL,
        &format!(
            "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{text_color}\"",
            js_number(FONT_SIZE_NODE_LABEL),
            js_number(FONT_WEIGHT_NODE_LABEL)
        ),
    )
}
