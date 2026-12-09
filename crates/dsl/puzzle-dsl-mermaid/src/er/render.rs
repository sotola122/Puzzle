// Ported from sotola122/beautiful-mermaid src/er/renderer.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use puzzle_dsl_core::{escape_xml_apos, js_number};

use super::types::{
    Cardinality, ErAttribute, PositionedErDiagram, PositionedErEntity, PositionedErRelationship,
};
use crate::RenderStyle;
use crate::graph::types::Point;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, measure_multiline,
    measure_text_width, render_multiline_text,
};
use crate::theme::{Theme, escape_attr, style_block, svg_open_tag};

const STROKE_OUTER: f64 = 1.0;
const STROKE_INNER: f64 = 0.75;
const STROKE_CONNECTOR: f64 = 1.0;
const ATTR_SIZE: f64 = 11.0;
const ATTR_WEIGHT: f64 = 400.0;
const KEY_SIZE: f64 = 9.0;
const KEY_WEIGHT: f64 = 600.0;

fn n(x: f64) -> String {
    js_number(x)
}

/// `renderErSvg`.
#[allow(clippy::vec_init_then_push)]
pub fn render_er_svg(d: &PositionedErDiagram, style: &RenderStyle) -> String {
    let theme = &style.theme;
    let mut parts: Vec<String> = Vec::new();
    parts.push(svg_open_tag(
        &n(d.width),
        &n(d.height),
        theme,
        style.transparent,
    ));
    parts.push(style_block(&style.font, Some(&style.mono_font)));
    parts.push("<defs>".to_owned());
    parts.push("</defs>".to_owned());
    for rel in &d.relationships {
        parts.push(render_relationship_line(theme, rel));
    }
    for e in &d.entities {
        parts.push(render_entity_box(theme, e));
    }
    for rel in &d.relationships {
        parts.push(render_cardinality(theme, rel));
    }
    for rel in &d.relationships {
        parts.push(render_relationship_label(theme, rel));
    }
    parts.push("</svg>".to_owned());
    parts.join("\n")
}

fn render_entity_box(theme: &Theme, e: &PositionedErEntity) -> String {
    let (x, y, width, height) = (e.x, e.y, e.width, e.height);
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "<g class=\"entity\" data-id=\"{}\" data-label=\"{}\">",
        escape_attr(&e.id),
        escape_attr(&e.label)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x), n(y), n(width), n(height), theme.node_fill, theme.node_stroke, n(STROKE_OUTER)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x), n(y), n(width), n(e.header_height), theme.group_hdr, theme.node_stroke, n(STROKE_OUTER)
    ));
    parts.push(format!(
        "  {}",
        render_multiline_text(
            &e.label,
            x + width / 2.0,
            y + e.header_height / 2.0,
            FONT_SIZE_NODE_LABEL,
            &format!(
                "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\"",
                n(FONT_SIZE_NODE_LABEL),
                theme.text
            )
        )
    ));
    let attr_top = y + e.header_height;
    parts.push(format!(
        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(x),
        n(attr_top),
        n(x + width),
        n(attr_top),
        theme.node_stroke,
        n(STROKE_INNER)
    ));
    for (i, attr) in e.attributes.iter().enumerate() {
        let row_y = attr_top + i as f64 * e.row_height + e.row_height / 2.0;
        parts.push(format!(
            "  {}",
            render_attribute(theme, attr, x, row_y, width).replace('\n', "\n  ")
        ));
    }
    if e.attributes.is_empty() {
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dy=\"0.35em\" font-size=\"{}\" fill=\"{}\" font-style=\"italic\">(no attributes)</text>",
            n(x + width / 2.0), n(attr_top + e.row_height / 2.0), n(ATTR_SIZE), theme.text_faint
        ));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn render_attribute(
    theme: &Theme,
    attr: &ErAttribute,
    box_x: f64,
    y: f64,
    box_width: f64,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let comment = attr.comment.as_deref().filter(|c| !c.is_empty());
    if let Some(comment) = comment {
        let tooltip = re!(r"(?i)<br\s*/?>").replace_all(comment, "\n");
        parts.push(format!("<g><title>{}</title>", escape_xml_apos(&tooltip)));
    }

    let mut key_width = 0.0;
    if !attr.keys.is_empty() {
        let key_text = attr.keys.join(",");
        key_width = measure_text_width(&key_text, KEY_SIZE, KEY_WEIGHT) + 8.0;
        parts.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"2\" ry=\"2\" fill=\"{}\" />",
            n(box_x + 6.0),
            n(y - 7.0),
            n(key_width),
            theme.key_badge
        ));
        parts.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dy=\"0.35em\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\">{key_text}</text>",
            n(box_x + 6.0 + key_width / 2.0), n(y), n(KEY_SIZE), n(KEY_WEIGHT), theme.text_sec
        ));
    }

    let type_x = box_x
        + 8.0
        + if key_width > 0.0 {
            key_width + 6.0
        } else {
            0.0
        };
    parts.push(format!(
        "<text x=\"{}\" y=\"{}\" class=\"mono\" dy=\"0.35em\" font-size=\"{}\" font-weight=\"{}\"><tspan fill=\"{}\">{}</tspan></text>",
        n(type_x), n(y), n(ATTR_SIZE), n(ATTR_WEIGHT), theme.text_muted, escape_xml_apos(&attr.type_)
    ));
    let name_x = box_x + box_width - 8.0;
    parts.push(format!(
        "<text x=\"{}\" y=\"{}\" class=\"mono\" text-anchor=\"end\" dy=\"0.35em\" font-size=\"{}\" font-weight=\"{}\"><tspan fill=\"{}\">{}</tspan></text>",
        n(name_x), n(y), n(ATTR_SIZE), n(ATTR_WEIGHT), theme.text_sec, escape_xml_apos(&attr.name)
    ));
    if comment.is_some() {
        parts.push("</g>".to_owned());
    }
    parts.join("\n")
}

fn render_relationship_line(theme: &Theme, rel: &PositionedErRelationship) -> String {
    if rel.points.len() < 2 {
        return String::new();
    }
    let path = rel
        .points
        .iter()
        .map(|p| format!("{},{}", n(p.x), n(p.y)))
        .collect::<Vec<_>>()
        .join(" ");
    let dash = if rel.identifying {
        ""
    } else {
        " stroke-dasharray=\"6 4\""
    };
    let label_attr = if rel.label.is_empty() {
        String::new()
    } else {
        format!(" data-label=\"{}\"", escape_attr(&rel.label))
    };
    let data = [
        "class=\"er-relationship\"".to_owned(),
        format!("data-entity1=\"{}\"", escape_attr(&rel.entity1)),
        format!("data-entity2=\"{}\"", escape_attr(&rel.entity2)),
        format!("data-cardinality1=\"{}\"", rel.cardinality1.as_str()),
        format!("data-cardinality2=\"{}\"", rel.cardinality2.as_str()),
        format!("data-identifying=\"{}\"", rel.identifying),
    ];
    format!(
        "<polyline {}{label_attr} points=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash} />",
        data.join(" "),
        theme.line,
        n(STROKE_CONNECTOR)
    )
}

fn render_relationship_label(theme: &Theme, rel: &PositionedErRelationship) -> String {
    if rel.label.is_empty() || rel.points.len() < 2 {
        return String::new();
    }
    let mid = midpoint(&rel.points);
    let metrics = measure_multiline(&rel.label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
    let bg_w = metrics.width + 8.0;
    let bg_h = metrics.height + 6.0;
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" ry=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.5\" />\n{}",
        n(mid.x - bg_w / 2.0),
        n(mid.y - bg_h / 2.0),
        n(bg_w),
        n(bg_h),
        theme.bg,
        theme.inner_stroke,
        render_multiline_text(
            &rel.label,
            mid.x,
            mid.y,
            FONT_SIZE_EDGE_LABEL,
            &format!(
                "text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"",
                n(FONT_SIZE_EDGE_LABEL),
                n(FONT_WEIGHT_EDGE_LABEL),
                theme.text_muted
            )
        )
    )
}

fn render_cardinality(theme: &Theme, rel: &PositionedErRelationship) -> String {
    if rel.points.len() < 2 {
        return String::new();
    }
    let a = render_crows_foot(theme, rel.points[0], rel.points[1], rel.cardinality1);
    let len = rel.points.len();
    let b = render_crows_foot(
        theme,
        rel.points[len - 1],
        rel.points[len - 2],
        rel.cardinality2,
    );
    [a, b].join("\n")
}

fn render_crows_foot(
    theme: &Theme,
    point: Point,
    toward: Point,
    cardinality: Cardinality,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let sw = n(STROKE_CONNECTOR + 0.25);
    let dx = point.x - toward.x;
    let dy = point.y - toward.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return String::new();
    }
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let tip_x = point.x - ux * 4.0;
    let tip_y = point.y - uy * 4.0;
    let back_x = point.x - ux * 16.0;
    let back_y = point.y - uy * 16.0;

    let has_one = matches!(cardinality, Cardinality::One | Cardinality::ZeroOne);
    let has_crow = matches!(cardinality, Cardinality::Many | Cardinality::ZeroMany);
    let has_circle = matches!(cardinality, Cardinality::ZeroOne | Cardinality::ZeroMany);
    let line = |x1: f64, y1: f64, x2: f64, y2: f64| {
        format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" />",
            n(x1),
            n(y1),
            n(x2),
            n(y2),
            theme.line
        )
    };

    if has_one {
        let half = 6.0;
        parts.push(line(
            tip_x + px * half,
            tip_y + py * half,
            tip_x - px * half,
            tip_y - py * half,
        ));
        let l2x = tip_x - ux * 4.0;
        let l2y = tip_y - uy * 4.0;
        parts.push(line(
            l2x + px * half,
            l2y + py * half,
            l2x - px * half,
            l2y - py * half,
        ));
    }
    if has_crow {
        let fan = 7.0;
        parts.push(line(tip_x + px * fan, tip_y + py * fan, back_x, back_y));
        parts.push(line(tip_x, tip_y, back_x, back_y));
        parts.push(line(tip_x - px * fan, tip_y - py * fan, back_x, back_y));
    }
    if has_circle {
        let offset = if has_crow { 20.0 } else { 12.0 };
        let cx = point.x - ux * offset;
        let cy = point.y - uy * offset;
        parts.push(format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" />",
            n(cx), n(cy), theme.bg, theme.line
        ));
    }
    parts.join("\n")
}

fn midpoint(points: &[Point]) -> Point {
    if points.is_empty() {
        return Point { x: 0.0, y: 0.0 };
    }
    if points.len() == 1 {
        return points[0];
    }
    let mut total = 0.0;
    for w in points.windows(2) {
        let dx = w[1].x - w[0].x;
        let dy = w[1].y - w[0].y;
        total += (dx * dx + dy * dy).sqrt();
    }
    if total == 0.0 {
        return points[0];
    }
    let half = total / 2.0;
    let mut walked = 0.0;
    for w in points.windows(2) {
        let dx = w[1].x - w[0].x;
        let dy = w[1].y - w[0].y;
        let seg = (dx * dx + dy * dy).sqrt();
        if walked + seg >= half {
            let t = if seg > 0.0 {
                (half - walked) / seg
            } else {
                0.0
            };
            return Point {
                x: w[0].x + dx * t,
                y: w[0].y + dy * t,
            };
        }
        walked += seg;
    }
    points[points.len() - 1]
}
