// Ported from sotola122/beautiful-mermaid src/sequence/renderer.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use puzzle_dsl_core::{js_number, svg_id};

use super::types::{
    Activation, ActorType, ArrowHead, Lifeline, LineStyle, PositionedActor, PositionedBlock,
    PositionedMessage, PositionedNote, PositionedSequence,
};
use crate::RenderStyle;
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, FONT_WEIGHT_GROUP_HEADER,
    FONT_WEIGHT_NODE_LABEL, measure_text_width, render_multiline_text,
};
use crate::theme::{Theme, escape_attr, style_block, svg_open_tag};

const STROKE_OUTER: f64 = 1.0;
const STROKE_INNER: f64 = 0.75;
const STROKE_CONNECTOR: f64 = 1.0;
const ARROW_W: f64 = 8.0;
const ARROW_H: f64 = 5.0;

fn n(x: f64) -> String {
    js_number(x)
}

struct Ctx<'a> {
    theme: &'a Theme,
    prefix: &'a str,
}

/// `renderSequenceSvg`.
#[allow(clippy::vec_init_then_push)]
pub fn render_sequence_svg(d: &PositionedSequence, style: &RenderStyle) -> String {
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
    parts.push(style_block(&style.font, None));
    parts.push("<defs>".to_owned());
    parts.push(arrow_marker_defs(&ctx));
    parts.push("</defs>".to_owned());
    for b in &d.blocks {
        parts.push(render_block(&ctx, b));
    }
    for l in &d.lifelines {
        parts.push(render_lifeline(&ctx, l));
    }
    for a in &d.activations {
        parts.push(render_activation(&ctx, a));
    }
    for m in &d.messages {
        parts.push(render_message(&ctx, m));
    }
    for note in &d.notes {
        parts.push(render_note(&ctx, note));
    }
    for a in &d.actors {
        parts.push(render_actor(&ctx, a));
    }
    parts.push("</svg>".to_owned());
    parts.join("\n")
}

fn arrow_marker_defs(ctx: &Ctx<'_>) -> String {
    let (w, h) = (ARROW_W, ARROW_H);
    let arrow = ctx.theme.arrow;
    format!(
        "  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"{}\" refY=\"{}\" orient=\"auto-start-reverse\">\n    <polygon points=\"0 0, {} {}, 0 {}\" fill=\"{arrow}\" />\n  </marker>\n  <marker id=\"{}\" markerWidth=\"{}\" markerHeight=\"{}\" refX=\"{}\" refY=\"{}\" orient=\"auto-start-reverse\">\n    <polyline points=\"0 0, {} {}, 0 {}\" fill=\"none\" stroke=\"{arrow}\" stroke-width=\"1\" />\n  </marker>",
        svg_id(ctx.prefix, "seq-arrow"),
        n(w),
        n(h),
        n(w),
        n(h / 2.0),
        n(w),
        n(h / 2.0),
        n(h),
        svg_id(ctx.prefix, "seq-arrow-open"),
        n(w),
        n(h),
        n(w),
        n(h / 2.0),
        n(w),
        n(h / 2.0),
        n(h),
    )
}

fn render_actor(ctx: &Ctx<'_>, actor: &PositionedActor) -> String {
    let (x, y, width, height) = (actor.x, actor.y, actor.width, actor.height);
    let theme = ctx.theme;
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "<g class=\"actor\" data-id=\"{}\" data-label=\"{}\" data-type=\"{}\">",
        escape_attr(&actor.id),
        escape_attr(&actor.label),
        actor.kind.as_str()
    ));
    let label_attrs = format!(
        "font-size=\"{}\" text-anchor=\"middle\" font-weight=\"{}\" fill=\"{}\"",
        n(FONT_SIZE_NODE_LABEL),
        n(FONT_WEIGHT_NODE_LABEL),
        theme.text
    );
    if actor.kind == ActorType::Actor {
        let s = (height / 24.0) * 0.9;
        let tx = x - 12.0 * s;
        let ty = y + (height - 24.0 * s) / 2.0;
        let sw = STROKE_OUTER / s;
        let stroke = theme.line;
        parts.push(format!(
            "  <g transform=\"translate({},{}) scale({})\">\n    <path d=\"M21 12C21 16.9706 16.9706 21 12 21C7.02944 21 3 16.9706 3 12C3 7.02944 7.02944 3 12 3C16.9706 3 21 7.02944 21 12Z\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" />\n    <path d=\"M15 10C15 11.6569 13.6569 13 12 13C10.3431 13 9 11.6569 9 10C9 8.34315 10.3431 7 12 7C13.6569 7 15 8.34315 15 10Z\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" />\n    <path d=\"M5.62842 18.3563C7.08963 17.0398 9.39997 16 12 16C14.6 16 16.9104 17.0398 18.3716 18.3563\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" />\n  </g>",
            n(tx), n(ty), n(s), n(sw), n(sw), n(sw)
        ));
        parts.push(format!(
            "  {}",
            render_multiline_text(
                &actor.label,
                x,
                y + height + 14.0,
                FONT_SIZE_NODE_LABEL,
                &label_attrs
            )
        ));
    } else {
        let box_x = x - width / 2.0;
        parts.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" ry=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
            n(box_x), n(y), n(width), n(height), theme.node_fill, theme.node_stroke, n(STROKE_OUTER)
        ));
        parts.push(format!(
            "  {}",
            render_multiline_text(
                &actor.label,
                x,
                y + height / 2.0,
                FONT_SIZE_NODE_LABEL,
                &label_attrs
            )
        ));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn render_lifeline(ctx: &Ctx<'_>, l: &Lifeline) -> String {
    format!(
        "<line class=\"lifeline\" data-actor=\"{}\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.75\" stroke-dasharray=\"6 4\" />",
        escape_attr(&l.actor_id),
        n(l.x),
        n(l.top_y),
        n(l.x),
        n(l.bottom_y),
        ctx.theme.line
    )
}

fn render_activation(ctx: &Ctx<'_>, a: &Activation) -> String {
    format!(
        "<rect class=\"activation\" data-actor=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        escape_attr(&a.actor_id),
        n(a.x),
        n(a.top_y),
        n(a.width),
        n(a.bottom_y - a.top_y),
        ctx.theme.node_fill,
        ctx.theme.node_stroke,
        n(STROKE_INNER)
    )
}

fn render_message(ctx: &Ctx<'_>, msg: &PositionedMessage) -> String {
    let theme = ctx.theme;
    let mut parts: Vec<String> = Vec::new();
    let dash = if msg.line_style == LineStyle::Dashed {
        " stroke-dasharray=\"6 4\""
    } else {
        ""
    };
    let marker_id = svg_id(
        ctx.prefix,
        if msg.arrow_head == ArrowHead::Filled {
            "seq-arrow"
        } else {
            "seq-arrow-open"
        },
    );
    parts.push(format!(
        "<g class=\"message\" data-from=\"{}\" data-to=\"{}\" data-label=\"{}\" data-line-style=\"{}\" data-arrow-head=\"{}\" data-self=\"{}\">",
        escape_attr(&msg.from), escape_attr(&msg.to), escape_attr(&msg.label),
        msg.line_style.as_str(), msg.arrow_head.as_str(), msg.is_self
    ));
    if msg.is_self {
        let loop_w = 30.0;
        let loop_h = 20.0;
        let label_padding = 8.0;
        parts.push(format!(
            "  <polyline points=\"{},{} {},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash} marker-end=\"url(#{marker_id})\" />",
            n(msg.x1), n(msg.y), n(msg.x1 + loop_w), n(msg.y), n(msg.x1 + loop_w), n(msg.y + loop_h),
            n(msg.x2), n(msg.y + loop_h), theme.line, n(STROKE_CONNECTOR)
        ));
        parts.push(format!(
            "  {}",
            render_multiline_text(
                &msg.label,
                msg.x1 + loop_w + label_padding,
                msg.y + loop_h / 2.0,
                FONT_SIZE_EDGE_LABEL,
                &format!(
                    "font-size=\"{}\" text-anchor=\"start\" font-weight=\"{}\" fill=\"{}\"",
                    n(FONT_SIZE_EDGE_LABEL),
                    n(FONT_WEIGHT_EDGE_LABEL),
                    theme.text_muted
                )
            )
        ));
    } else {
        parts.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{dash} marker-end=\"url(#{marker_id})\" />",
            n(msg.x1), n(msg.y), n(msg.x2), n(msg.y), theme.line, n(STROKE_CONNECTOR)
        ));
        let mid_x = f64::midpoint(msg.x1, msg.x2);
        parts.push(format!(
            "  {}",
            render_multiline_text(
                &msg.label,
                mid_x,
                msg.y - 10.0,
                FONT_SIZE_EDGE_LABEL,
                &format!(
                    "font-size=\"{}\" text-anchor=\"middle\" font-weight=\"{}\" fill=\"{}\"",
                    n(FONT_SIZE_EDGE_LABEL),
                    n(FONT_WEIGHT_EDGE_LABEL),
                    theme.text_muted
                )
            )
        ));
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn render_block(ctx: &Ctx<'_>, block: &PositionedBlock) -> String {
    let theme = ctx.theme;
    let mut parts: Vec<String> = Vec::new();
    let label_attr = if block.label.is_empty() {
        String::new()
    } else {
        format!(" data-label=\"{}\"", escape_attr(&block.label))
    };
    parts.push(format!(
        "<g class=\"block\" data-type=\"{}\"{label_attr}>",
        escape_attr(&block.kind)
    ));
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0\" ry=\"0\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(block.x), n(block.y), n(block.width), n(block.height), theme.node_stroke, n(STROKE_OUTER)
    ));
    let label_text = format!(
        "{}{}",
        block.kind,
        if block.label.is_empty() {
            String::new()
        } else {
            format!(" [{}]", block.label)
        }
    );
    let first_line = label_text.split('\n').next().unwrap_or("");
    let tab_width =
        measure_text_width(first_line, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_GROUP_HEADER) + 16.0;
    let tab_height = 18.0;
    parts.push(format!(
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />",
        n(block.x), n(block.y), n(tab_width), n(tab_height), theme.group_hdr, theme.node_stroke, n(STROKE_OUTER)
    ));
    parts.push(format!(
        "  {}",
        render_multiline_text(
            &label_text,
            block.x + 6.0,
            block.y + tab_height / 2.0,
            FONT_SIZE_EDGE_LABEL,
            &format!(
                "font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"",
                n(FONT_SIZE_EDGE_LABEL),
                n(FONT_WEIGHT_GROUP_HEADER),
                theme.text_sec
            )
        )
    ));
    for divider in &block.dividers {
        parts.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.75\" stroke-dasharray=\"6 4\" />",
            n(block.x), n(divider.y), n(block.x + block.width), n(divider.y), theme.line
        ));
        if !divider.label.is_empty() {
            parts.push(format!(
                "  {}",
                render_multiline_text(
                    &format!("[{}]", divider.label),
                    block.x + 8.0,
                    divider.y + 14.0,
                    FONT_SIZE_EDGE_LABEL,
                    &format!(
                        "font-size=\"{}\" text-anchor=\"start\" font-weight=\"{}\" fill=\"{}\"",
                        n(FONT_SIZE_EDGE_LABEL),
                        n(FONT_WEIGHT_EDGE_LABEL),
                        theme.text_muted
                    )
                )
            ));
        }
    }
    parts.push("</g>".to_owned());
    parts.join("\n")
}

fn render_note(ctx: &Ctx<'_>, note: &PositionedNote) -> String {
    let theme = ctx.theme;
    let fold = 6.0;
    let (x, y, w, h) = (note.x, note.y, note.width, note.height);
    let actors_attr = if note.actors.is_empty() {
        String::new()
    } else {
        format!(
            " data-actors=\"{}\"",
            note.actors
                .iter()
                .map(|a| escape_attr(a))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let position_attr = format!(" data-position=\"{}\"", escape_attr(note.position.as_str()));
    let body = [
        format!("{},{}", n(x), n(y)),
        format!("{},{}", n(x + w - fold), n(y)),
        format!("{},{}", n(x + w), n(y + fold)),
        format!("{},{}", n(x + w), n(y + h)),
        format!("{},{}", n(x), n(y + h)),
    ]
    .join(" ");
    format!(
        "<g class=\"note\"{position_attr}{actors_attr}>\n  <polygon points=\"{body}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n  <polygon points=\"{},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" />\n  {}\n</g>",
        theme.bg,
        theme.node_stroke,
        n(STROKE_INNER),
        n(x + w - fold),
        n(y),
        n(x + w),
        n(y + fold),
        n(x + w - fold),
        n(y + fold),
        theme.inner_stroke,
        theme.node_stroke,
        n(STROKE_INNER),
        render_multiline_text(
            &note.text,
            x + w / 2.0,
            y + h / 2.0,
            FONT_SIZE_EDGE_LABEL,
            &format!(
                "font-size=\"{}\" text-anchor=\"middle\" font-weight=\"{}\" fill=\"{}\"",
                n(FONT_SIZE_EDGE_LABEL),
                n(FONT_WEIGHT_EDGE_LABEL),
                theme.text_muted
            )
        )
    )
}
