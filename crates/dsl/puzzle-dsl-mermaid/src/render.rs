// Ported from sotola122/beautiful-mermaid src/index.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

//! The entry points: routing by diagram type, and the `Request` adapter for `puzzle-dsl`.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Output, Rendered, Request, Svg, diagnostic, render_failure};

use crate::codes;
use crate::detect::{DiagramType, detect_diagram_type, detect_extended_kind, is_wireglyph_source};
use crate::geometry::Guard;
use crate::graph;
use crate::options::{MermaidOptions, RenderStyle};

/// `decodeXML` of the `entities` package: the five XML entities and numeric references.
pub fn decode_xml(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    re!(r"&(?:(amp|lt|gt|quot|apos)|#([0-9]+)|#[xX]([0-9a-fA-F]+));")
        .replace_all(text, |caps: &regex::Captures<'_>| {
            if let Some(name) = caps.get(1) {
                return match name.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    _ => "'",
                }
                .to_owned();
            }
            let code = if let Some(dec) = caps.get(2) {
                dec.as_str().parse::<u32>().ok()
            } else {
                caps.get(3)
                    .and_then(|h| u32::from_str_radix(h.as_str(), 16).ok())
            };
            // Invalid code points decode to U+FFFD, as in `entities`.
            code.map_or('\u{fffd}', |c| char::from_u32(c).unwrap_or('\u{fffd}'))
                .to_string()
        })
        .into_owned()
}

/// `renderMermaidSVG`: the SVG text of a Mermaid source.
pub fn render_svg(text: &str, options: &MermaidOptions) -> Result<String, Diagnostics> {
    let text = decode_xml(text);

    if is_wireglyph_source(&text) {
        let kind = detect_extended_kind(&text).map_or("packet", |k| k.as_str());
        return Err(diagnostic(
            codes::BM_E_ROUTE_WIREGYPH,
            format!("{kind} diagrams are rendered by @sotola122/wireglyph"),
        )
        .into());
    }

    let style = RenderStyle::from_options(options);
    match detect_diagram_type(&text) {
        DiagramType::Flowchart => render_flowchart(&text, options, &style),
        DiagramType::Sequence => render_sequence(&text, &style),
        DiagramType::Class => render_class(&text, &style),
        DiagramType::Er => render_er(&text, &style),
        DiagramType::XyChart => render_xychart(&text, &style),
        DiagramType::Swimlane => render_swimlane(&text, options, &style),
    }
}

fn render_flowchart(
    text: &str,
    options: &MermaidOptions,
    style: &RenderStyle,
) -> Result<String, Diagnostics> {
    let parsed = graph::parser::parse_mermaid(text).map_err(|e| render_failure(e.0))?;
    let positioned =
        graph::layout::layout_graph(&parsed, &options.layout()).map_err(render_failure)?;
    let mut guard = Guard::new("flowchart");
    graph::geometry(&positioned, &mut guard);
    guard.finish()?;
    Ok(graph::render::render_svg(&positioned, style))
}

fn render_sequence(text: &str, style: &RenderStyle) -> Result<String, Diagnostics> {
    let lines = graph::parser::source_lines(text);
    let diagram = crate::sequence::parse_sequence(&lines);
    let positioned = crate::sequence::layout_sequence(&diagram);
    let mut guard = Guard::new("sequence");
    crate::sequence::geometry(&positioned, &mut guard);
    guard.finish()?;
    Ok(crate::sequence::render_sequence_svg(&positioned, style))
}

fn render_class(text: &str, style: &RenderStyle) -> Result<String, Diagnostics> {
    let lines = graph::parser::source_lines(text);
    let diagram = crate::class::parse_class(&lines);
    let positioned = crate::class::layout_class(&diagram).map_err(render_failure)?;
    let mut guard = Guard::new("class");
    crate::class::geometry(&positioned, &mut guard);
    guard.finish()?;
    Ok(crate::class::render_class_svg(&positioned, style))
}

fn render_swimlane(
    text: &str,
    options: &MermaidOptions,
    style: &RenderStyle,
) -> Result<String, Diagnostics> {
    let diagram = crate::swimlane::parse_swimlane(text)?;
    let layout_options = crate::swimlane::SwimlaneOptions {
        padding: options.padding,
        node_spacing: options.node_spacing,
        layer_spacing: options.layer_spacing,
    };
    let layout = crate::swimlane::layout_swimlane(&diagram, &layout_options)?;
    let mut guard = Guard::new("swimlane");
    crate::swimlane::geometry(&layout, &mut guard);
    guard.finish()?;
    Ok(crate::swimlane::render_swimlane_svg(
        &layout,
        style,
        diagram.accessibility.as_ref(),
    ))
}

fn render_er(text: &str, style: &RenderStyle) -> Result<String, Diagnostics> {
    let lines = graph::parser::source_lines(text);
    let diagram = crate::er::parse_er(&lines);
    let positioned = crate::er::layout_er(&diagram).map_err(render_failure)?;
    let mut guard = Guard::new("er");
    crate::er::geometry(&positioned, &mut guard);
    guard.finish()?;
    Ok(crate::er::render_er_svg(&positioned, style))
}

fn render_xychart(text: &str, style: &RenderStyle) -> Result<String, Diagnostics> {
    let lines = graph::parser::source_lines(text);
    let chart = crate::xychart::parse_xychart(&lines);
    let positioned = crate::xychart::layout_xychart(&chart);
    let mut guard = Guard::new("xychart");
    crate::xychart::geometry(&positioned, &mut guard);
    guard.finish()?;
    Ok(crate::xychart::render_xychart_svg(&positioned, style))
}

/// The renderer as `puzzle-dsl` calls it: palette, fonts and id prefix from the request.
/// The SVG is transparent (the paper is white; no page-coloured box around the figure).
pub fn render(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let options = MermaidOptions {
        colors: request.options.palette.mermaid_colors(),
        font: request.options.fonts.body_stack(),
        mono_font: request.options.fonts.mono_stack(),
        transparent: true,
        id_prefix: request.id_prefix.to_owned(),
        ..MermaidOptions::default()
    };
    let xml = render_svg(request.source, &options)?;
    let svg = Svg::from_xml(xml, "")
        .ok_or_else(|| render_failure("the SVG has no readable width and height"))?;
    Ok(Rendered::new(Output::Svg(vec![svg])))
}
