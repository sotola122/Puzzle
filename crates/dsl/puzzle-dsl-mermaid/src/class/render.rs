// Ported from sotola122/beautiful-mermaid src/class/renderer.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use puzzle_dsl_core::{escape_xml_apos, js_number, svg_id};

use super::layout::BOX_PAD_X;
use super::types::{
    ClassMember, MarkerAt, PositionedClassDiagram, PositionedClassNode,
    PositionedClassRelationship, RelationshipType,
};
use crate::RenderStyle;
use crate::graph::types::Point;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, render_multiline_text,
};
use crate::theme::{Theme, escape_attr, style_block, svg_open_tag};

const STROKE_OUTER: f64 = 1.0;
const STROKE_INNER: f64 = 0.75;
const STROKE_CONNECTOR: f64 = 1.0;
const MEMBER_SIZE: f64 = 11.0;
const MEMBER_WEIGHT: f64 = 400.0;
const ANNOTATION_SIZE: f64 = 10.0;
const ANNOTATION_WEIGHT: f64 = 500.0;

fn n(x: f64) -> String {
    js_number(x)
}

struct Ctx<'a> {
    theme: &'a Theme,
    prefix: &'a str,
}

impl Ctx<'_> {
    fn id(&self, name: &str) -> String {
        svg_id(self.prefix, name)
    }
}

/// `renderClassSvg`.
#[allow(clippy::vec_init_then_push)]
pub fn render_class_svg(d: &PositionedClassDiagram, style: &RenderStyle) -> String {
    let ctx = Ctx {
        theme: &style.theme,
        prefix: &style.id_prefix,
    };
    let mut parts: Vec<String> = Vec::new();
    parts.push(svg_open_tag(
        &n(d.width),
        &n(d.height),
        ctx.theme,
        style.transparent,
    ));
    parts.push(style_block(&style.font, Some(&style.mono_font)));
    parts.push("<defs>".to_owned());
    parts.push(marker_defs(&ctx));
    parts.push("</defs>".to_owned());
    for rel in &d.relationships {
        parts.push(render_relationship(&ctx, rel));
    }
    for cls in &d.classes {
        parts.push(render_class_box(&ctx, cls));
    }
    for rel in &d.relationships {
        parts.push(render_relationship_labels(&ctx, rel));
    }
    parts.push("</svg>".to_owned());
    parts.join("\n")
}

fn marker_defs(ctx: &Ctx<'_>) -> String {
    let arrow = ctx.theme.arrow;
    let bg = ctx.theme.bg;
    format!(
        "  <marker id=\"{}\" markerWidth=\"12\" markerHeight=\"10\" refX=\"12\" refY=\"5\" orient=\"auto-start-reverse\">\n    <polygon points=\"0 0, 12 5, 0 10\" fill=\"{bg}\" stroke=\"{arrow}\" stroke-width=\"1.5\" />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"12\" markerHeight=\"10\" refX=\"0\" refY=\"5\" orient=\"auto-start-reverse\">\n    <polygon points=\"6 0, 12 5, 6 10, 0 5\" fill=\"{arrow}\" stroke=\"{arrow}\" stroke-width=\"1\" />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"12\" markerHeight=\"10\" refX=\"0\" refY=\"5\" orient=\"auto-start-reverse\">\n    <polygon points=\"6 0, 12 5, 6 10, 0 5\" fill=\"{bg}\" stroke=\"{arrow}\" stroke-width=\"1.5\" />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"8\" markerHeight=\"6\" refX=\"8\" refY=\"3\" orient=\"auto-start-reverse\">\n    <polyline points=\"0 0, 8 3, 0 6\" fill=\"none\" stroke=\"{arrow}\" stroke-width=\"1.5\" />\n  </marker>",
        ctx.id("cls-inherit"),
        ctx.id("cls-composition"),
        ctx.id("cls-aggregation"),
        ctx.id("cls-arrow"),
    )
}

fn render_class_box(ctx: &Ctx<'_>, cls: &PositionedClassNode) -> String {
    let theme = ctx.theme;
    let (x, y, width, height) = (cls.x, cls.y, cls.width, cls.height);
    let mut parts: Vec<String> = Vec::new();
    let annotation_attr = cls
        .annotation
        .as_deref()
        .filter(|a| !a.is_empty())
        .map_or(String::new(), |a| {
            format!(" data-annotation=\"{}\"", escape_attr(a))
        });
    parts.push(format!(
        "<g class=\"class-node\" data-id=\"{}\" data-label=\"{}\"{annotation_attr}>",
        escape_attr(&cls.id),
        escape_attr(&cls.label)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x), n(y), n(width), n(height), theme.node_fill, theme.node_stroke, n(STROKE_OUTER)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x), n(y), n(width), n(cls.header_height), theme.group_hdr, theme.node_stroke, n(STROKE_OUTER)
    ));

    let mut name_y = y + cls.header_height / 2.0;
    if let Some(annotation) = cls.annotation.as_deref().filter(|a| !a.is_empty()) {
        let annot_y = y + 12.0;
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dy=\"0.35em\" font-size=\"{}\" font-weight=\"{}\" font-style=\"italic\" fill=\"{}\">&lt;&lt;{}&gt;&gt;</text>",
            n(x + width / 2.0), n(annot_y), n(ANNOTATION_SIZE), n(ANNOTATION_WEIGHT), theme.text_muted,
            escape_xml_apos(annotation)
        ));
        name_y = y + cls.header_height / 2.0 + 6.0;
    }
    parts.push(format!(
        "  {}",
        render_multiline_text(
            &cls.label,
            x + width / 2.0,
            name_y,
            FONT_SIZE_NODE_LABEL,
            &format!(
                "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\"",
                n(FONT_SIZE_NODE_LABEL),
                theme.text
            )
        )
    ));

    let attr_top = y + cls.header_height;
    parts.push(format!(
        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(attr_top),
        n(x + width),
        n(attr_top),
        theme.node_stroke,
        n(STROKE_INNER)
    ));
    let row_h = 20.0;
    for (i, member) in cls.attributes.iter().enumerate() {
        let member_y = attr_top + 4.0 + i as f64 * row_h + row_h / 2.0;
        parts.push(format!(
            "  {}",
            render_member(ctx, member, x + BOX_PAD_X, member_y)
        ));
    }
    let method_top = attr_top + cls.attr_height;
    parts.push(format!(
        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(method_top),
        n(x + width),
        n(method_top),
        theme.node_stroke,
        n(STROKE_INNER)
    ));
    for (i, member) in cls.methods.iter().enumerate() {
        let member_y = method_top + 4.0 + i as f64 * row_h + row_h / 2.0;
        parts.push(format!(
            "  {}",
            render_member(ctx, member, x + BOX_PAD_X, member_y)
        ));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn render_member(ctx: &Ctx<'_>, member: &ClassMember, x: f64, y: f64) -> String {
    let theme = ctx.theme;
    let font_style = if member.is_abstract {
        " font-style=\"italic\""
    } else {
        ""
    };
    let decoration = if member.is_static {
        " text-decoration=\"underline\""
    } else {
        ""
    };
    let mut spans: Vec<String> = Vec::new();
    if !member.visibility.is_empty() {
        spans.push(format!(
            "<tspan fill=\"{}\">{} </tspan>",
            theme.text_faint,
            escape_xml_apos(&member.visibility)
        ));
    }
    let display = if member.is_method {
        format!(
            "{}({})",
            member.name,
            member.params.as_deref().unwrap_or("")
        )
    } else {
        member.name.clone()
    };
    spans.push(format!(
        "<tspan fill=\"{}\">{}</tspan>",
        theme.text_sec,
        escape_xml_apos(&display)
    ));
    if let Some(t) = member.type_.as_deref().filter(|t| !t.is_empty()) {
        spans.push(format!("<tspan fill=\"{}\">: </tspan>", theme.text_faint));
        spans.push(format!(
            "<tspan fill=\"{}\">{}</tspan>",
            theme.text_muted,
            escape_xml_apos(t)
        ));
    }
    format!(
        "<text x=\"{}\" y=\"{}\" class=\"mono\" dy=\"0.35em\" font-size=\"{}\" font-weight=\"{}\"{font_style}{decoration}>{}</text>",
        n(x),
        n(y),
        n(MEMBER_SIZE),
        n(MEMBER_WEIGHT),
        spans.join("")
    )
}

fn marker_def_id(t: RelationshipType) -> &'static str {
    match t {
        RelationshipType::Inheritance | RelationshipType::Realization => "cls-inherit",
        RelationshipType::Composition => "cls-composition",
        RelationshipType::Aggregation => "cls-aggregation",
        RelationshipType::Association | RelationshipType::Dependency => "cls-arrow",
    }
}

fn render_relationship(ctx: &Ctx<'_>, rel: &PositionedClassRelationship) -> String {
    if rel.points.len() < 2 {
        return String::new();
    }
    let path = rel
        .points
        .iter()
        .map(|p| format!("{},{}", n(p.x), n(p.y)))
        .collect::<Vec<_>>()
        .join(" ");
    let dashed = matches!(
        rel.type_,
        RelationshipType::Dependency | RelationshipType::Realization
    );
    let dash = if dashed {
        " stroke-dasharray=\"6 4\""
    } else {
        ""
    };
    let marker_id = ctx.id(marker_def_id(rel.type_));
    let markers = match rel.marker_at {
        MarkerAt::From => format!(" marker-start=\"url(#{marker_id})\""),
        MarkerAt::To => format!(" marker-end=\"url(#{marker_id})\""),
    };
    let mut data = vec![
        "class=\"class-relationship\"".to_owned(),
        format!("data-from=\"{}\"", escape_attr(&rel.from)),
        format!("data-to=\"{}\"", escape_attr(&rel.to)),
        format!("data-type=\"{}\"", rel.type_.as_str()),
        format!("data-marker-at=\"{}\"", rel.marker_at.as_str()),
    ];
    if let Some(l) = rel.label.as_deref().filter(|l| !l.is_empty()) {
        data.push(format!("data-label=\"{}\"", escape_attr(l)));
    }
    if let Some(c) = rel.from_cardinality.as_deref().filter(|l| !l.is_empty()) {
        data.push(format!("data-from-cardinality=\"{}\"", escape_attr(c)));
    }
    if let Some(c) = rel.to_cardinality.as_deref().filter(|l| !l.is_empty()) {
        data.push(format!("data-to-cardinality=\"{}\"", escape_attr(c)));
    }
    format!(
        "<polyline {} points=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash}{markers} />",
        data.join(" "),
        ctx.theme.line,
        n(STROKE_CONNECTOR)
    )
}

fn cardinality_offset(from: Point, to: Point) -> Point {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    if dx.abs() > dy.abs() {
        return Point {
            x: if dx > 0.0 { 14.0 } else { -14.0 },
            y: -10.0,
        };
    }
    Point {
        x: -14.0,
        y: if dy > 0.0 { 14.0 } else { -14.0 },
    }
}

fn render_relationship_labels(ctx: &Ctx<'_>, rel: &PositionedClassRelationship) -> String {
    let label = rel.label.as_deref().filter(|l| !l.is_empty());
    let from_card = rel.from_cardinality.as_deref().filter(|l| !l.is_empty());
    let to_card = rel.to_cardinality.as_deref().filter(|l| !l.is_empty());
    if label.is_none() && from_card.is_none() && to_card.is_none() {
        return String::new();
    }
    if rel.points.len() < 2 {
        return String::new();
    }
    let attrs = format!(
        "font-size=\"{}\" text-anchor=\"middle\" font-weight=\"{}\" fill=\"{}\"",
        n(FONT_SIZE_EDGE_LABEL),
        n(FONT_WEIGHT_EDGE_LABEL),
        ctx.theme.text_muted
    );
    let mut parts: Vec<String> = Vec::new();
    if let Some(label) = label {
        let pos = rel
            .label_position
            .unwrap_or_else(|| rel.points[rel.points.len() / 2]);
        parts.push(render_multiline_text(
            label,
            pos.x,
            pos.y - 8.0,
            FONT_SIZE_EDGE_LABEL,
            &attrs,
        ));
    }
    if let Some(card) = from_card {
        let p = rel.points[0];
        let off = cardinality_offset(p, rel.points[1]);
        parts.push(render_multiline_text(
            card,
            p.x + off.x,
            p.y + off.y,
            FONT_SIZE_EDGE_LABEL,
            &attrs,
        ));
    }
    if let Some(card) = to_card {
        let p = rel.points[rel.points.len() - 1];
        let off = cardinality_offset(p, rel.points[rel.points.len() - 2]);
        parts.push(render_multiline_text(
            card,
            p.x + off.x,
            p.y + off.y,
            FONT_SIZE_EDGE_LABEL,
            &attrs,
        ));
    }
    parts.join("\n")
}
