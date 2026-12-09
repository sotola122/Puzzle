// Ported from Wireglyph (not publicly available) src/render/xml.ts (MIT, Copyright (c) sotola122)
//
//! SVG rendering of packet pages and memory maps, and the shared drawing
//! primitives.

use puzzle_dsl_core::{Attrs, Color, SvgWriter};

use crate::model::{Point, Rect};

pub mod dipsw_svg;
pub mod memorymap_svg;
pub mod packet_svg;

/// A colour as the `#rrggbb` text written into attributes.
pub(crate) fn hex(color: Color) -> String {
    color.to_hex()
}

/// `<rect>`; the attribute order is the original's.
pub(crate) fn rect(
    w: &mut SvgWriter,
    bounds: Rect,
    fill: &str,
    stroke: &str,
    stroke_width: f64,
    rx: Option<f64>,
    class: Option<&str>,
) {
    let attrs = Attrs::new()
        .set("x", bounds.x)
        .set("y", bounds.y)
        .set("width", bounds.width)
        .set("height", bounds.height)
        .set("rx", rx)
        .set("fill", fill)
        .set("stroke", stroke)
        .set("stroke-width", stroke_width)
        .set("class", class);
    w.empty("rect", &attrs);
}

/// `<line>`.
pub(crate) fn line(
    w: &mut SvgWriter,
    from: Point,
    to: Point,
    stroke: &str,
    stroke_width: f64,
    dash: Option<&str>,
) {
    let attrs = Attrs::new()
        .set("x1", from.x)
        .set("y1", from.y)
        .set("x2", to.x)
        .set("y2", to.y)
        .set("stroke", stroke)
        .set("stroke-width", stroke_width)
        .set("stroke-dasharray", dash);
    w.empty("line", &attrs);
}

/// The look of a piece of text.
#[derive(Clone, Copy)]
pub(crate) struct TextStyle<'a> {
    pub size: f64,
    pub weight: Option<u32>,
    pub fill: &'a str,
    /// `start`, `middle` or `end`; absent for none.
    pub anchor: Option<&'a str>,
    pub font_family: &'a str,
}

fn text_attrs(x: f64, y: f64, style: &TextStyle<'_>) -> Attrs {
    Attrs::new()
        .set("x", x)
        .set("y", y)
        .set("font-size", style.size)
        .set("font-weight", style.weight)
        .set("fill", style.fill)
        .set("text-anchor", style.anchor)
        .set("font-family", style.font_family)
}

/// `<text>`.
pub(crate) fn text(w: &mut SvgWriter, x: f64, y: f64, body: &str, style: &TextStyle<'_>) {
    w.text("text", &text_attrs(x, y, style), body);
}

/// One `<text>` with a `<tspan>` per line (the first at `y`, each next one
/// `line_height` lower), or a plain `<text>` for at most one line.
pub(crate) fn lines(
    w: &mut SvgWriter,
    lines: &[String],
    x: f64,
    y: f64,
    line_height: f64,
    style: &TextStyle<'_>,
) {
    if lines.len() <= 1 {
        text(w, x, y, lines.first().map_or("", String::as_str), style);
        return;
    }
    let mut spans = String::new();
    for (i, line) in lines.iter().enumerate() {
        spans.push_str("<tspan x=\"");
        spans.push_str(&puzzle_dsl_core::js_number(x));
        if i > 0 {
            spans.push_str("\" dy=\"");
            spans.push_str(&puzzle_dsl_core::js_number(line_height));
        }
        spans.push_str("\">");
        spans.push_str(&puzzle_dsl_core::escape_xml(line));
        spans.push_str("</tspan>");
    }
    w.raw_element("text", &text_attrs(x, y, style), &spans);
}
