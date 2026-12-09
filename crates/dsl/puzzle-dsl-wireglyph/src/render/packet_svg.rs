// Ported from Wireglyph (not publicly available) src/render/packet-svg.ts (MIT, Copyright (c) sotola122)
//
//! SVG of packet pages (and register maps, which are packets with bit
//! numbering).
//!
//! Layers are drawn in the original's order: all rulers and fields, then
//! callouts and connectors, then detail panels, so that panels never hide a
//! connector. Every colour is a `#rrggbb` value from the page's palette.

use puzzle_dsl_core::{
    Attrs, PacketColors, PacketWidth, SvgWriter, js_number, round_to_fixed, svg_id, to_fixed,
};

use crate::ast::ByteRange;
use crate::diagnostics::WireglyphError;
use crate::layout::packet::{
    ConnectorLayout, FieldCalloutLayout, FieldTextLayout, LineGroupLayout, PacketPageLayout,
    RulerMode, fields_in_line, format_range, intersect, layout_packet_pages_with_theme, range_size,
};
use crate::layout::theme::{RenderOptions, resolve_packet_theme};
use crate::layout::tokens::{
    self as t, BORDER_STRONG_WIDTH, BORDER_WIDTH, CONNECTOR_DASHED, CONNECTOR_DOTTED,
    CONNECTOR_STROKE_WIDTH, DETAIL_PADDING_X, FontSizes, MARGIN_X, TEXT_DESCENT, WIDTH,
    column_width, detail_panel, page_header, usable_width,
};
use crate::model::{
    BitsView, ConnectorKind, DetailPanelMeasure, NormalizedPacketDiagram, NormalizedPacketField,
    Point, PresetName, Rect,
};
use crate::render::{TextStyle, hex, line, lines, rect, text};

/// `RenderedSvgPage`.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedSvgPage {
    pub svg: String,
    /// 1-based.
    pub page_index: usize,
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub byte_ranges: Vec<ByteRange>,
}

/// Colours as the text written into attributes.
struct Palette {
    title_bg: String,
    meta_bg: String,
    field_bg: String,
    detail_bg: String,
    detail_header_bg: String,
    border: String,
    border_strong: String,
    grid: String,
    text: String,
    muted: String,
    accent: String,
    connector: String,
}

impl Palette {
    fn new(c: &PacketColors) -> Self {
        Self {
            title_bg: hex(c.title_bg),
            meta_bg: hex(c.meta_bg),
            field_bg: hex(c.field_bg),
            detail_bg: hex(c.detail_bg),
            detail_header_bg: hex(c.detail_header_bg),
            border: hex(c.border),
            border_strong: hex(c.border_strong),
            grid: hex(c.grid),
            text: hex(c.text),
            muted: hex(c.muted),
            accent: hex(c.accent),
            connector: hex(c.connector),
        }
    }
}

struct Ctx<'a> {
    fonts: &'a FontSizes,
    font_family: &'a str,
    colors: Palette,
    id_prefix: &'a str,
}

impl Ctx<'_> {
    fn style<'s>(
        &'s self,
        size: f64,
        weight: Option<u32>,
        fill: &'s str,
        anchor: Option<&'s str>,
    ) -> TextStyle<'s> {
        TextStyle {
            size,
            weight,
            fill,
            anchor: Some(anchor.unwrap_or("start")),
            font_family: self.font_family,
        }
    }

    fn marker_id(&self) -> String {
        svg_id(self.id_prefix, "pkt-arrow")
    }
}

fn polyline(
    w: &mut SvgWriter,
    points: &[Point],
    kind: ConnectorKind,
    marker_id: Option<&str>,
    ctx: &Ctx<'_>,
) {
    let dash = match kind {
        ConnectorKind::Dashed => Some(CONNECTOR_DASHED),
        ConnectorKind::Dotted => Some(CONNECTOR_DOTTED),
        _ => None,
    };
    let list = points
        .iter()
        .map(|p| format!("{},{}", to_fixed(p.x, 2), to_fixed(p.y, 2)))
        .collect::<Vec<_>>()
        .join(" ");
    let kind_name = match kind {
        ConnectorKind::Dashed => "dashed",
        ConnectorKind::Dotted => "dotted",
        _ => "solid",
    };
    let attrs = Attrs::new()
        .raw("points", list)
        .set("fill", "none")
        .set("stroke", &ctx.colors.connector)
        .set("stroke-width", CONNECTOR_STROKE_WIDTH)
        .set("stroke-dasharray", dash)
        .set("stroke-linecap", "round")
        .set("stroke-linejoin", "round")
        .set("marker-end", marker_id.map(|id| format!("url(#{id})")))
        .set("data-connector-kind", kind_name);
    w.empty("polyline", &attrs);
}

fn text_bounds_height(font_size: f64) -> f64 {
    font_size * (1.0 + TEXT_DESCENT)
}

fn badge_text_baseline_offset(height: f64, font_size: f64) -> f64 {
    (height - text_bounds_height(font_size)) / 2.0 + font_size
}

fn badge(w: &mut SvgWriter, bounds: Rect, label: &str, ctx: &Ctx<'_>) {
    rect(
        w,
        bounds,
        "#ffffff",
        &ctx.colors.border_strong,
        BORDER_WIDTH,
        Some(bounds.height / 2.0),
        None,
    );
    text(
        w,
        bounds.x + bounds.width / 2.0,
        bounds.y + badge_text_baseline_offset(bounds.height, ctx.fonts.badge),
        label,
        &ctx.style(
            ctx.fonts.badge,
            Some(700),
            &ctx.colors.accent,
            Some("middle"),
        ),
    );
}

fn render_field(
    w: &mut SvgWriter,
    field: &NormalizedPacketField,
    bounds: Rect,
    source_range: ByteRange,
    layout: &FieldTextLayout,
    ctx: &Ctx<'_>,
) {
    let accent = matches!(field.preset, PresetName::Accent | PresetName::Note);
    let centre = bounds.x + bounds.width / 2.0;
    rect(
        w,
        bounds,
        &ctx.colors.field_bg,
        &ctx.colors.border,
        BORDER_WIDTH,
        None,
        None,
    );
    lines(
        w,
        &layout.label_lines,
        centre,
        bounds.y + layout.label_baseline_offset,
        layout.label_line_height,
        &ctx.style(
            layout.label_font_size,
            Some(700),
            if accent {
                &ctx.colors.accent
            } else {
                &ctx.colors.text
            },
            Some("middle"),
        ),
    );
    if let Some(offset) = layout.size_baseline_offset {
        let label = field
            .size_label
            .clone()
            .unwrap_or_else(|| range_size(source_range));
        text(
            w,
            centre,
            bounds.y + offset,
            &label,
            &ctx.style(ctx.fonts.size, None, &ctx.colors.muted, Some("middle")),
        );
    }
    if field.value.as_deref().is_some_and(|v| !v.is_empty()) {
        let offset = layout
            .value_baseline_offset
            .or(layout.size_baseline_offset)
            .unwrap_or(layout.label_baseline_offset);
        lines(
            w,
            &layout.value_lines,
            centre,
            bounds.y + offset,
            layout.value_font_size * t::field_text::LABEL_LINE_HEIGHT,
            &ctx.style(
                layout.value_font_size,
                None,
                &ctx.colors.text,
                Some("middle"),
            ),
        );
    }
}

/// The ruler label of a column segment: byte ranges (`B1-4`) for packets, bit
/// ranges, most significant first (`7:0`, or `7`), for register maps.
fn format_ruler_label(segment: ByteRange, packet: &NormalizedPacketDiagram) -> String {
    if packet.numbering.as_deref() != Some("bit") {
        return format_range(segment);
    }
    let msb = packet.cols - segment.start;
    let lsb = packet.cols - segment.end;
    if msb == lsb {
        js_number(msb)
    } else {
        format!("{}:{}", js_number(msb), js_number(lsb))
    }
}

fn render_ruler(
    w: &mut SvgWriter,
    y: f64,
    line_start: f64,
    line_end: f64,
    mode: RulerMode,
    packet: &NormalizedPacketDiagram,
    ctx: &Ctx<'_>,
) {
    let cols = line_end - line_start + 1.0;
    let col_w = column_width(cols);
    rect(
        w,
        Rect {
            x: MARGIN_X,
            y,
            width: usable_width(),
            height: t::RULER_HEIGHT,
        },
        "#ffffff",
        &ctx.colors.border,
        BORDER_WIDTH,
        None,
        None,
    );
    if mode != RulerMode::Field {
        let mut i = 0.0;
        while i <= cols {
            let x = MARGIN_X + i * col_w;
            line(
                w,
                Point { x, y },
                Point {
                    x,
                    y: y + t::RULER_HEIGHT,
                },
                &ctx.colors.border,
                1.0,
                None,
            );
            i += 1.0;
        }
    }

    match mode {
        RulerMode::Field => {
            for index in fields_in_line(packet, line_start, line_end) {
                let Some(segment) = intersect(packet.fields[index].range, line_start, line_end)
                else {
                    continue;
                };
                let seg_cols = segment.end - segment.start + 1.0;
                let seg_x = MARGIN_X + (segment.start - line_start) * col_w;
                let seg_width = seg_cols * col_w;
                line(
                    w,
                    Point { x: seg_x, y },
                    Point {
                        x: seg_x,
                        y: y + t::RULER_HEIGHT,
                    },
                    &ctx.colors.border_strong,
                    1.2,
                    None,
                );
                text(
                    w,
                    seg_x + seg_width / 2.0,
                    y + 15.0,
                    &format_ruler_label(segment, packet),
                    &ctx.style(ctx.fonts.ruler, Some(700), &ctx.colors.text, Some("middle")),
                );
            }
        }
        RulerMode::Byte => {
            let mut i = 0.0;
            while i < cols {
                let byte = line_start + i;
                text(
                    w,
                    MARGIN_X + (i + 0.5) * col_w,
                    y + 15.0,
                    &format!("B{}", js_number(byte)),
                    &ctx.style(ctx.fonts.ruler, Some(700), &ctx.colors.text, Some("middle")),
                );
                i += 1.0;
            }
        }
        RulerMode::None | RulerMode::Other => {}
    }
}

fn render_detail_panel(
    w: &mut SvgWriter,
    field: &NormalizedPacketField,
    x: f64,
    y: f64,
    width: f64,
    measure: &DetailPanelMeasure,
    ctx: &Ctx<'_>,
) {
    let Some(detail) = &field.detail else {
        return;
    };
    let header_height = measure.header_height;
    rect(
        w,
        Rect {
            x,
            y,
            width,
            height: measure.height,
        },
        &ctx.colors.detail_bg,
        &ctx.colors.border_strong,
        BORDER_STRONG_WIDTH,
        Some(6.0),
        Some("detail-panel"),
    );
    rect(
        w,
        Rect {
            x,
            y,
            width,
            height: header_height,
        },
        &ctx.colors.detail_header_bg,
        &ctx.colors.border_strong,
        BORDER_WIDTH,
        Some(6.0),
        None,
    );
    line(
        w,
        Point {
            x,
            y: y + header_height,
        },
        Point {
            x: x + width,
            y: y + header_height,
        },
        &ctx.colors.border_strong,
        BORDER_WIDTH,
        None,
    );

    let badge_width = 140.0_f64
        .min(70.0_f64.max(measure.badge_label.chars().count() as f64 * ctx.fonts.badge + 16.0));
    lines(
        w,
        &measure.title_lines,
        x + 14.0,
        y + measure.title_baseline_offset,
        ctx.fonts.detail_title * 1.25,
        &ctx.style(ctx.fonts.detail_title, Some(700), &ctx.colors.accent, None),
    );
    badge(
        w,
        Rect {
            x: if measure.header_stacked {
                x + 14.0
            } else {
                x + width - badge_width - 14.0
            },
            y: y + measure.badge_y_offset,
            width: badge_width,
            height: measure.badge_height,
        },
        &measure.badge_label,
        ctx,
    );

    let body = Rect {
        x: x + DETAIL_PADDING_X,
        y: y + measure.body_offset_y,
        width: width - DETAIL_PADDING_X * 2.0,
        height: measure.body_height,
    };
    rect(
        w,
        body,
        "#ffffff",
        &ctx.colors.grid,
        BORDER_WIDTH,
        None,
        None,
    );

    let row_offset = |index: usize| -> f64 {
        measure
            .row_heights
            .iter()
            .take(index)
            .fold(0.0, |sum, h| sum + h)
    };
    let grid_line = |w: &mut SvgWriter, from: Point, to: Point| {
        line(w, from, to, &ctx.colors.grid, 1.0, None);
    };

    if detail.bits_view == BitsView::Stack {
        let c1 = body.width * 0.28;
        let c2 = body.width * 0.46;
        grid_line(
            w,
            Point {
                x: body.x + c1,
                y: body.y,
            },
            Point {
                x: body.x + c1,
                y: body.y + body.height,
            },
        );
        grid_line(
            w,
            Point {
                x: body.x + c1 + c2,
                y: body.y,
            },
            Point {
                x: body.x + c1 + c2,
                y: body.y + body.height,
            },
        );
        let stack_line = ctx.fonts.detail_stack * detail_panel::stack::VALUE_LINE_HEIGHT;
        for (i, bit) in detail.bits.iter().enumerate() {
            let layout = &measure.row_layouts[i];
            let row_y = body.y + row_offset(i);
            if i > 0 {
                grid_line(
                    w,
                    Point {
                        x: body.x,
                        y: row_y,
                    },
                    Point {
                        x: body.x + body.width,
                        y: row_y,
                    },
                );
            }
            w.open(
                "g",
                &Attrs::new().set("data-bit-preset", bit.preset.as_str()),
            );
            lines(
                w,
                &layout.range_lines,
                body.x + 10.0,
                row_y + layout.primary_baseline_offset,
                stack_line,
                &ctx.style(ctx.fonts.detail_stack, None, &ctx.colors.text, None),
            );
            lines(
                w,
                &layout.label_lines,
                body.x + c1 + 12.0,
                row_y + layout.primary_baseline_offset,
                stack_line,
                &ctx.style(ctx.fonts.detail_stack, Some(700), &ctx.colors.accent, None),
            );
            lines(
                w,
                &layout.width_lines,
                body.x + body.width - 10.0,
                row_y + layout.primary_baseline_offset,
                stack_line,
                &ctx.style(ctx.fonts.detail_stack, None, &ctx.colors.text, Some("end")),
            );
            if !layout.value_lines.is_empty() {
                lines(
                    w,
                    &layout.value_lines,
                    body.x + c1 + 12.0,
                    row_y
                        + layout
                            .value_baseline_offset
                            .unwrap_or(layout.primary_baseline_offset),
                    ctx.fonts.detail_body * detail_panel::stack::VALUE_LINE_HEIGHT,
                    &ctx.style(ctx.fonts.detail_body, None, &ctx.colors.muted, None),
                );
            }
            w.close();
        }
    } else {
        let bit_cols = measure.bits_columns;
        let effective_rows = measure.rows.max(1);
        let cw = body.width / bit_cols as f64;
        for c in 1..bit_cols {
            let cx = body.x + c as f64 * cw;
            grid_line(
                w,
                Point { x: cx, y: body.y },
                Point {
                    x: cx,
                    y: body.y + body.height,
                },
            );
        }
        for r in 1..effective_rows {
            let ry = body.y + row_offset(r);
            grid_line(
                w,
                Point { x: body.x, y: ry },
                Point {
                    x: body.x + body.width,
                    y: ry,
                },
            );
        }
        let grid_line_height = ctx.fonts.detail_body * detail_panel::grid::LINE_HEIGHT;
        for (i, bit) in detail.bits.iter().enumerate() {
            let layout = &measure.row_layouts[i];
            let c = i % bit_cols;
            let r = i / bit_cols;
            let tx = body.x + c as f64 * cw + 10.0;
            let row_y = body.y + row_offset(r);
            w.open(
                "g",
                &Attrs::new().set("data-bit-preset", bit.preset.as_str()),
            );
            lines(
                w,
                &layout.range_lines,
                tx,
                row_y + layout.primary_baseline_offset,
                grid_line_height,
                &ctx.style(ctx.fonts.detail_body, Some(700), &ctx.colors.accent, None),
            );
            lines(
                w,
                &layout.label_lines,
                tx,
                row_y
                    + layout
                        .secondary_baseline_offset
                        .unwrap_or(layout.primary_baseline_offset),
                grid_line_height,
                &ctx.style(ctx.fonts.detail_body, None, &ctx.colors.text, None),
            );
            if !layout.value_lines.is_empty() {
                lines(
                    w,
                    &layout.value_lines,
                    tx,
                    row_y
                        + layout
                            .value_baseline_offset
                            .unwrap_or(layout.primary_baseline_offset),
                    grid_line_height,
                    &ctx.style(ctx.fonts.detail_body, None, &ctx.colors.muted, None),
                );
            }
            w.close();
        }
    }
}

fn emit_connector(w: &mut SvgWriter, connector: &ConnectorLayout, marker_id: &str, ctx: &Ctx<'_>) {
    polyline(w, &connector.points, connector.kind, Some(marker_id), ctx);
}

fn emit_callout(w: &mut SvgWriter, callout: &FieldCalloutLayout, ctx: &Ctx<'_>) {
    polyline(w, &callout.leader, ConnectorKind::Dotted, None, ctx);
    text(
        w,
        callout.x,
        callout.baseline_y,
        &callout.text,
        &ctx.style(callout.font_size, None, &ctx.colors.text, Some("middle")),
    );
}

fn emit_fields(
    w: &mut SvgWriter,
    packet: &NormalizedPacketDiagram,
    group: &LineGroupLayout,
    ctx: &Ctx<'_>,
) {
    if !group.include_field {
        return;
    }
    render_ruler(
        w,
        group.y,
        group.line_start,
        group.line_end,
        group.ruler_mode,
        packet,
        ctx,
    );
    for entry in &group.fields {
        render_field(
            w,
            &packet.fields[entry.field],
            entry.bounds,
            entry.source_range,
            &entry.text,
            ctx,
        );
    }
}

fn emit_connectors(w: &mut SvgWriter, group: &LineGroupLayout, ctx: &Ctx<'_>) {
    let marker_id = ctx.marker_id();
    for callout in &group.callouts {
        emit_callout(w, callout, ctx);
    }
    for connector in &group.connectors {
        emit_connector(w, connector, &marker_id, ctx);
    }
}

fn emit_panels(
    w: &mut SvgWriter,
    packet: &NormalizedPacketDiagram,
    group: &LineGroupLayout,
    ctx: &Ctx<'_>,
) {
    for panel in &group.panels {
        render_detail_panel(
            w,
            &packet.fields[panel.field],
            panel.x,
            panel.y,
            panel.width,
            &panel.measure,
            ctx,
        );
    }
}

/// A number with at most four decimals, as text. `svgUserUnit`.
fn svg_user_unit(value: f64) -> String {
    js_number(round_to_fixed(value, 4))
}

fn arrow_marker(w: &mut SvgWriter, ctx: &Ctx<'_>) {
    w.open("defs", &Attrs::new());
    w.open(
        "marker",
        &Attrs::new()
            .set("id", ctx.marker_id())
            .set("viewBox", "0 0 10 10")
            .set("refX", 9)
            .set("refY", 5)
            .set("markerWidth", 7)
            .set("markerHeight", 7)
            .set("orient", "auto"),
    );
    w.empty(
        "path",
        &Attrs::new()
            .set("d", "M 0 0 L 10 5 L 0 10 z")
            .set("fill", &ctx.colors.connector),
    );
    w.close();
    w.close();
}

fn render_page_from_layout(
    packet: &NormalizedPacketDiagram,
    page: &PacketPageLayout,
) -> RenderedSvgPage {
    let ctx = Ctx {
        fonts: &page.fonts,
        font_family: &page.font_family,
        colors: Palette::new(&page.colors),
        id_prefix: &page.id_prefix,
    };
    let root_id = (!page.id_prefix.is_empty())
        .then(|| svg_id(&page.id_prefix, &format!("packet-p{}", page.page_index)));
    let mut attrs = Attrs::new()
        .set("xmlns", "http://www.w3.org/2000/svg")
        .set("id", root_id)
        .set(
            "viewBox",
            format!("0 0 {} {}", js_number(WIDTH), svg_user_unit(page.height)),
        )
        .set("role", "img")
        .set(
            "aria-label",
            format!("{} page {}", packet.title, page.page_index),
        )
        .set("class", "packet-diagram-svg");
    if page.width_mode == PacketWidth::Available && !page.standalone {
        attrs = attrs.set(
            "style",
            "width:100%;height:auto;display:block;margin:0 auto;",
        );
    } else {
        attrs = attrs
            .set("width", format!("{}mm", js_number(page.content_width_mm)))
            .set(
                "height",
                format!(
                    "{}mm",
                    svg_user_unit(page.height / WIDTH * page.content_width_mm)
                ),
            );
    }

    let mut w = SvgWriter::new();
    w.open("svg", &attrs);
    w.raw_element(
        "style",
        &Attrs::new(),
        &format!(
            "<![CDATA[.packet-diagram-svg text{{font-family:{};}}]]>",
            page.font_family
        ),
    );
    arrow_marker(&mut w, &ctx);

    if let Some(header) = &page.header {
        rect(
            &mut w,
            header.title_box,
            &ctx.colors.title_bg,
            &ctx.colors.border,
            BORDER_WIDTH,
            Some(4.0),
            None,
        );
        lines(
            &mut w,
            &header.title_lines,
            MARGIN_X + 14.0,
            header.title_baseline_y,
            ctx.fonts.title * page_header::title::LINE_HEIGHT,
            &ctx.style(ctx.fonts.title, Some(700), &ctx.colors.text, None),
        );
        rect(
            &mut w,
            header.meta_box,
            &ctx.colors.meta_bg,
            &ctx.colors.border,
            BORDER_WIDTH,
            None,
            None,
        );
        if packet.meta.as_deref().is_some_and(|m| !m.is_empty()) {
            lines(
                &mut w,
                &header.meta_lines,
                MARGIN_X + 14.0,
                header.meta_baseline_y,
                ctx.fonts.meta * page_header::meta::LINE_HEIGHT,
                &ctx.style(ctx.fonts.meta, None, &ctx.colors.muted, None),
            );
        }
    }

    for group in &page.slices {
        emit_fields(&mut w, packet, group, &ctx);
    }
    for group in &page.slices {
        emit_connectors(&mut w, group, &ctx);
    }
    for group in &page.slices {
        emit_panels(&mut w, packet, group, &ctx);
    }
    w.close();

    RenderedSvgPage {
        svg: w.finish(),
        page_index: page.page_index,
        title: packet.title.clone(),
        width: WIDTH,
        height: page.height,
        byte_ranges: page.byte_ranges.clone(),
    }
}

/// `renderPacketPages`: the pages of `packet`, one SVG each.
pub fn render_packet_pages(
    packet: &NormalizedPacketDiagram,
    options: &RenderOptions,
) -> Result<Vec<RenderedSvgPage>, WireglyphError> {
    let theme = resolve_packet_theme(options)?;
    let pages = layout_packet_pages_with_theme(packet, options, &theme)?;
    Ok(pages
        .iter()
        .map(|page| render_page_from_layout(packet, page))
        .collect())
}

/// `renderPacketSvgParity`: the pages wrapped in `<figure>` elements for HTML.
pub fn render_packet_svg_parity(
    packet: &NormalizedPacketDiagram,
    options: &RenderOptions,
) -> Result<String, WireglyphError> {
    let pages = render_packet_pages(packet, options)?;
    let (mode, class) = match options.width_mode {
        PacketWidth::Available => ("available", " packet-diagram-available"),
        PacketWidth::Fixed => ("fixed", " packet-diagram-fixed"),
    };
    Ok(pages
        .iter()
        .map(|page| {
            format!(
                "<figure class=\"packet-diagram-figure{class}\" data-width-mode=\"{mode}\" data-packet-version=\"5\" data-diagram-renderer=\"svg-parity\" data-packet-page=\"{}\">\n{}\n</figure>",
                page.page_index,
                page.svg.trim_end()
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
