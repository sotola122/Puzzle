// Ported from Wireglyph (not publicly available) src/render/dipsw-svg.ts (MIT, Copyright (c) sotola122)
//
//! SVG of a DIP switch table: the table alone, with every cell outlined.
//!
//! Header cells are grey and bold, a switch that is ON is a darker cell with
//! bold `ON`, OFF is plain, and don't-care is a muted dash.

use puzzle_dsl_core::{Attrs, PacketColors, SvgWriter, js_number, round_to_fixed, svg_id};

use crate::diagnostics::WireglyphError;
use crate::layout::dipsw::{DipswCellKind, DipswCellLayout, LINE_HEIGHT, PAD_X, layout_dipsw};
use crate::layout::text::packet_text_block_height;
use crate::layout::theme::{RenderOptions, resolve_packet_theme};
use crate::layout::tokens::{BORDER_WIDTH, WIDTH};
use crate::parser::dipsw::{DipswCellState, DipswParseResult};
use crate::render::{TextStyle, hex, lines};

/// Weight of the column headings and switch labels.
const HEADER_WEIGHT: u32 = 700;

struct CellStyle {
    fill: String,
    color: String,
    weight: Option<u32>,
    centered: bool,
}

fn style_for(cell: &DipswCellLayout, colors: &PacketColors) -> CellStyle {
    let style = |fill, color, weight, centered| CellStyle {
        fill: hex(fill),
        color: hex(color),
        weight,
        centered,
    };
    match cell.kind {
        DipswCellKind::ColumnHeader | DipswCellKind::SwitchLabel => style(
            colors.detail_header_bg,
            colors.text,
            Some(HEADER_WEIGHT),
            true,
        ),
        DipswCellKind::Bit => style(colors.detail_header_bg, colors.muted, None, true),
        DipswCellKind::Label | DipswCellKind::Note => {
            style(colors.detail_bg, colors.text, None, false)
        }
        DipswCellKind::Value => style(colors.detail_bg, colors.text, None, true),
        DipswCellKind::State => match cell.state {
            Some(DipswCellState::On) => style(colors.title_bg, colors.text, Some(700), true),
            Some(DipswCellState::Any) => style(colors.detail_bg, colors.muted, None, true),
            _ => style(colors.detail_bg, colors.text, None, true),
        },
    }
}

fn state_name(state: DipswCellState) -> &'static str {
    match state {
        DipswCellState::On => "on",
        DipswCellState::Off => "off",
        DipswCellState::Any => "any",
    }
}

fn render_cell(w: &mut SvgWriter, cell: &DipswCellLayout, colors: &PacketColors, family: &str) {
    let style = style_for(cell, colors);
    let mut attrs = Attrs::new()
        .set("x", cell.x)
        .set("y", cell.y)
        .set("width", cell.width)
        .set("height", cell.height)
        .set("fill", &style.fill)
        .set("stroke", hex(colors.border))
        .set("stroke-width", BORDER_WIDTH);
    match cell.kind {
        DipswCellKind::State => {
            attrs = attrs
                .set("data-dipsw-cell", cell.state.map(state_name))
                .set("data-dipsw-switch", cell.switch_label.as_deref());
        }
        DipswCellKind::Label => {
            attrs = attrs.set("data-dipsw-row", cell.pattern.as_deref());
        }
        _ => {}
    }
    w.empty("rect", &attrs);
    if cell.lines.is_empty() {
        return;
    }
    let line_height = cell.font_size * LINE_HEIGHT;
    let block_height = packet_text_block_height(&cell.lines, cell.font_size, line_height);
    let (x, anchor) = if style.centered {
        (cell.x + cell.width / 2.0, Some("middle"))
    } else {
        (cell.x + PAD_X, None)
    };
    lines(
        w,
        &cell.lines,
        x,
        cell.y + (cell.height - block_height) / 2.0 + cell.font_size,
        line_height,
        &TextStyle {
            size: cell.font_size,
            weight: style.weight,
            fill: &style.color,
            anchor,
            font_family: family,
        },
    );
}

/// `renderDipswFromParse`. The options that matter are the colours, font
/// sizes and family, content width and id prefix; width mode, pagination,
/// `standalone` and the bands do not apply to a table.
pub fn render_dipsw_from_parse(
    parsed: &DipswParseResult,
    options: &RenderOptions,
) -> Result<String, WireglyphError> {
    let theme = resolve_packet_theme(options)?;
    let layout = layout_dipsw(parsed, &theme)?;
    let height = layout.height;
    let mm_height = round_to_fixed(height / WIDTH * options.content_width_mm, 4);
    let root_id = (!options.id_prefix.is_empty()).then(|| svg_id(&options.id_prefix, "dipsw"));
    let mut w = SvgWriter::new();
    w.open(
        "svg",
        &Attrs::new()
            .set("xmlns", "http://www.w3.org/2000/svg")
            .set("id", root_id)
            .set(
                "viewBox",
                format!("0 0 {} {}", js_number(WIDTH), js_number(height)),
            )
            .set("role", "img")
            .set("aria-label", parsed.title.as_str())
            .set("class", "dipsw-svg")
            .set(
                "width",
                format!("{}mm", js_number(options.content_width_mm)),
            )
            .set("height", format!("{}mm", js_number(mm_height))),
    );
    for cell in &layout.cells {
        render_cell(&mut w, cell, &theme.colors, &theme.font_family);
    }
    w.close();
    Ok(w.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::dipsw::parse_dipsw_dsl;

    fn svg(source: &str) -> String {
        let options = RenderOptions {
            content_width_mm: 160.0,
            id_prefix: "f1-".to_owned(),
            ..RenderOptions::default()
        };
        render_dipsw_from_parse(&parse_dipsw_dsl(source, 1).unwrap(), &options).unwrap()
    }

    #[test]
    fn every_switch_of_every_row_is_a_marked_cell() {
        let xml = svg("width: 3\nswitch: S1-S3\n0b1x0 Mixed\n0b000 Off");
        assert_eq!(xml.matches("data-dipsw-cell=\"on\"").count(), 1);
        assert_eq!(xml.matches("data-dipsw-cell=\"any\"").count(), 1);
        assert_eq!(xml.matches("data-dipsw-cell=\"off\"").count(), 4);
        assert!(xml.contains("data-dipsw-switch=\"S2\""));
        assert_eq!(xml.matches("data-dipsw-row=").count(), 2);
        assert!(xml.contains("data-dipsw-row=\"0b1x0\""));
    }

    #[test]
    fn the_root_names_the_table_and_is_sized_for_the_body_width() {
        let xml = svg("title: Selector <A>\nwidth: 1\n0b1 On");
        assert!(xml.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" id=\"f1-dipsw\""));
        assert!(xml.contains("aria-label=\"Selector &lt;A&gt;\""));
        assert!(xml.contains("class=\"dipsw-svg\" width=\"160mm\""));
        assert!(xml.contains(">b0<"));
    }

    #[test]
    fn the_note_column_appears_only_when_a_row_has_a_note() {
        assert!(!svg("width: 1\n0b1 On").contains(">Note<"));
        assert!(svg("width: 1\n0b1 On | Why").contains(">Note<"));
    }

    #[test]
    fn labels_are_escaped() {
        let xml = svg("width: 1\n0b1 A & B <x>");
        assert!(xml.contains("A &amp; B &lt;x&gt;"));
    }
}
