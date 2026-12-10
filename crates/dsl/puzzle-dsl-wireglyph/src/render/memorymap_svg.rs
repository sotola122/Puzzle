// Ported from Wireglyph (not publicly available) src/render/memorymap-svg.ts (MIT, Copyright (c) sotola122)
//
//! SVG of a memory map: a vertical address axis, high addresses up, one band
//! per region (not to scale) and a dashed band for each gap between regions.

use puzzle_dsl_core::{Attrs, PacketColors, SvgWriter, js_number, round_to_fixed};

use crate::diagnostics::WireglyphError;
use crate::js;
use crate::layout::text::{fit_then_wrap, packet_text_block_height};
use crate::layout::theme::{RenderOptions, resolve_packet_theme};
use crate::layout::tokens::{self as t, BORDER_WIDTH, MARGIN_X, WIDTH, page_header};
use crate::model::Rect;
use crate::parser::memorymap::{MemoryMapParseResult, MemoryMapRegion, format_address_span};
use crate::render::{TextStyle, hex, lines, rect, text};
use puzzle_dsl_core::svg_id;

const BAND_MIN: f64 = 56.0;
const GAP_H: f64 = 32.0;
const ADDR_COL: f64 = 168.0;
const SIZE_COL: f64 = 150.0;
const PAD: f64 = 12.0;
const CAPTION_H: f64 = 22.0;

enum Band<'a> {
    Region {
        region: &'a MemoryMapRegion,
        size_label: String,
    },
    Gap {
        start: f64,
        end: f64,
    },
}

/// Hex digits of the widest address, at least four.
fn hex_width(regions: &[MemoryMapRegion]) -> usize {
    let max = regions
        .iter()
        .flat_map(|region| [region.start, region.end])
        .fold(0.0, f64::max);
    js::to_hex(max).len().max(4)
}

fn format_hex(value: f64, digits: usize) -> String {
    format!("0x{:0>digits$}", js::to_hex(value).to_uppercase())
}

fn fill_for(preset: &str, colors: &PacketColors) -> String {
    hex(match preset {
        "accent" => colors.region_accent,
        "note" => colors.region_note,
        "warn" => colors.region_warn,
        "error" => colors.region_error,
        "fixed" => colors.region_fixed,
        "muted" => colors.region_muted,
        _ => colors.field_bg,
    })
}

/// Regions from the highest address down, with a gap band where addresses are skipped.
fn to_bands(regions: &[MemoryMapRegion]) -> Vec<Band<'_>> {
    let mut ordered: Vec<&MemoryMapRegion> = regions.iter().collect();
    ordered.sort_by(|a, b| {
        b.start
            .partial_cmp(&a.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut bands = Vec::new();
    for (i, region) in ordered.iter().enumerate() {
        bands.push(Band::Region {
            region,
            size_label: format_address_span(region.start, region.end),
        });
        if let Some(next) = ordered.get(i + 1)
            && region.start > next.end + 1.0
        {
            bands.push(Band::Gap {
                start: next.end + 1.0,
                end: region.start - 1.0,
            });
        }
    }
    bands
}

fn ts<'a>(
    family: &'a str,
    size: f64,
    weight: Option<u32>,
    fill: &'a str,
    anchor: Option<&'a str>,
) -> TextStyle<'a> {
    TextStyle {
        size,
        weight,
        fill,
        anchor,
        font_family: family,
    }
}

struct BandLayout<'a> {
    band: Band<'a>,
    y: f64,
    height: f64,
    label_lines: Vec<String>,
    label_font_size: f64,
}

/// `renderMemoryMapFromParse`. The options that matter are the colours, font
/// sizes and family, content width, id prefix and `bands`; width mode,
/// pagination and `standalone` do not apply to a memory map.
pub fn render_memory_map_from_parse(
    parsed: &MemoryMapParseResult,
    options: &RenderOptions,
) -> Result<String, WireglyphError> {
    struct Header {
        title_y: f64,
        title_h: f64,
        title_lines: Vec<String>,
        title_size: f64,
        meta_y: f64,
        meta_h: f64,
        meta_lines: Vec<String>,
        meta_size: f64,
    }

    let theme = resolve_packet_theme(options)?;
    let fonts = &theme.fonts;
    let colors = &theme.colors;
    let digits = hex_width(&parsed.regions);
    let bands = to_bands(&parsed.regions);
    let inner = WIDTH - MARGIN_X * 2.0;
    let label_width = 48.0_f64.max(inner - ADDR_COL - SIZE_COL - PAD * 2.0);
    let meta = parsed.ast.meta.as_deref().filter(|m| !m.is_empty());

    let mut y = page_header::TOP;
    let header = if options.bands {
        let title_fit = fit_then_wrap(
            &parsed.ast.title,
            inner - 28.0,
            fonts.title,
            theme.min_font_floor,
        )?;
        let meta_fit = match meta {
            Some(meta) => Some(fit_then_wrap(
                meta,
                inner - 28.0,
                fonts.meta,
                theme.min_font_floor,
            )?),
            None => None,
        };
        let title_h = t::TITLE_HEIGHT.max(
            page_header::title::PADDING_TOP
                + packet_text_block_height(
                    &title_fit.lines,
                    title_fit.font_size,
                    title_fit.font_size * 1.25,
                )
                + page_header::title::PADDING_BOTTOM,
        );
        let meta_h = match &meta_fit {
            Some(fit) => t::META_HEIGHT.max(
                page_header::meta::PADDING_TOP
                    + packet_text_block_height(&fit.lines, fit.font_size, fit.font_size * 1.25)
                    + page_header::meta::PADDING_BOTTOM,
            ),
            None => t::META_HEIGHT,
        };
        let title_y = y;
        y += title_h;
        let meta_y = y;
        y += meta_h + 8.0;
        Some(Header {
            title_y,
            title_h,
            title_lines: title_fit.lines,
            title_size: title_fit.font_size,
            meta_y,
            meta_h,
            meta_size: meta_fit.as_ref().map_or(fonts.meta, |f| f.font_size),
            meta_lines: meta_fit.map_or_default(|f| f.lines),
        })
    } else {
        None
    };
    let caption_y = y;
    y += CAPTION_H + 10.0;

    let mut layouts: Vec<BandLayout> = Vec::new();
    for band in bands {
        match &band {
            Band::Gap { .. } => {
                layouts.push(BandLayout {
                    band,
                    y,
                    height: GAP_H,
                    label_lines: Vec::new(),
                    label_font_size: fonts.label,
                });
                y += GAP_H + 6.0;
            }
            Band::Region { region, .. } => {
                let fitted = fit_then_wrap(
                    &region.label,
                    label_width,
                    fonts.label,
                    theme.min_font_floor,
                )?;
                let height = BAND_MIN.max(
                    16.0 + packet_text_block_height(
                        &fitted.lines,
                        fitted.font_size,
                        fitted.font_size * 1.4,
                    ),
                );
                layouts.push(BandLayout {
                    band,
                    y,
                    height,
                    label_lines: fitted.lines,
                    label_font_size: fitted.font_size,
                });
                y += height + 6.0;
            }
        }
    }
    let height = y + 20.0;
    let mm_height = round_to_fixed(height / WIDTH * options.content_width_mm, 4);
    let root_id = (!options.id_prefix.is_empty()).then(|| svg_id(&options.id_prefix, "memorymap"));

    let ink = hex(colors.text);
    let muted = hex(colors.muted);
    let accent = hex(colors.accent);
    let border = hex(colors.border);
    let family = theme.font_family.as_str();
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
            .set("aria-label", parsed.ast.title.as_str())
            .set("class", "memory-map-svg")
            .set(
                "width",
                format!("{}mm", js_number(options.content_width_mm)),
            )
            .set("height", format!("{}mm", js_number(mm_height))),
    );
    w.raw_element(
        "style",
        &Attrs::new(),
        &format!("<![CDATA[.memory-map-svg text{{font-family:{family};}}]]>"),
    );
    let x = MARGIN_X;
    if let Some(header) = &header {
        rect(
            &mut w,
            Rect {
                x,
                y: header.title_y,
                width: inner,
                height: header.title_h,
            },
            &hex(colors.title_bg),
            &border,
            BORDER_WIDTH,
            Some(4.0),
            None,
        );
        lines(
            &mut w,
            &header.title_lines,
            x + 14.0,
            header.title_y + page_header::title::PADDING_TOP + header.title_size,
            header.title_size * 1.25,
            &ts(family, header.title_size, Some(700), &ink, None),
        );
        rect(
            &mut w,
            Rect {
                x,
                y: header.meta_y,
                width: inner,
                height: header.meta_h,
            },
            &hex(colors.meta_bg),
            &border,
            BORDER_WIDTH,
            None,
            None,
        );
        if meta.is_some() {
            lines(
                &mut w,
                &header.meta_lines,
                x + 14.0,
                header.meta_y + page_header::meta::PADDING_TOP + header.meta_size,
                header.meta_size * 1.25,
                &ts(family, header.meta_size, None, &muted, None),
            );
        }
    }
    text(
        &mut w,
        x + 14.0,
        caption_y + 16.0,
        "address axis vertical \u{b7} high address up \u{b7} not to scale",
        &ts(family, fonts.badge, None, &muted, None),
    );

    for item in &layouts {
        match &item.band {
            Band::Gap { start, end } => {
                let mid_y = item.y + item.height / 2.0;
                w.empty(
                    "rect",
                    &Attrs::new()
                        .set("x", x)
                        .set("y", item.y)
                        .set("width", inner)
                        .set("height", item.height)
                        .set("fill", hex(colors.gap_bg))
                        .set("stroke", &border)
                        .set("stroke-width", 1)
                        .set("stroke-dasharray", "4 4")
                        .set(
                            "data-memory-gap",
                            format!(
                                "{}-{}",
                                format_hex(*start, digits),
                                format_hex(*end, digits)
                            ),
                        ),
                );
                text(
                    &mut w,
                    x + inner / 2.0,
                    mid_y + 4.0,
                    &format!(
                        "gap {}\u{2013}{}",
                        format_hex(*start, digits),
                        format_hex(*end, digits)
                    ),
                    &ts(family, fonts.badge, None, &muted, Some("middle")),
                );
            }
            Band::Region { region, size_label } => {
                w.empty(
                    "rect",
                    &Attrs::new()
                        .set("x", x)
                        .set("y", item.y)
                        .set("width", inner)
                        .set("height", item.height)
                        .set("rx", 3)
                        .set("fill", fill_for(&region.preset, colors))
                        .set("stroke", &border)
                        .set("stroke-width", BORDER_WIDTH)
                        .set("data-memory-region", region.label.as_str()),
                );
                text(
                    &mut w,
                    x + 12.0,
                    item.y + 20.0,
                    &format_hex(region.end, digits),
                    &ts(family, fonts.size, None, &muted, None),
                );
                text(
                    &mut w,
                    x + 12.0,
                    item.y + item.height - 10.0,
                    &format_hex(region.start, digits),
                    &ts(family, fonts.size, None, &muted, None),
                );
                let label_x = x + ADDR_COL;
                let mut label_y = item.y + 22.0;
                for line in &item.label_lines {
                    text(
                        &mut w,
                        label_x,
                        label_y,
                        line,
                        &ts(family, item.label_font_size, Some(700), &ink, None),
                    );
                    label_y += item.label_font_size * 1.4;
                }
                text(
                    &mut w,
                    x + inner - 12.0,
                    item.y + item.height / 2.0 - 4.0,
                    size_label,
                    &ts(family, fonts.size, None, &muted, Some("end")),
                );
                text(
                    &mut w,
                    x + inner - 12.0,
                    item.y + item.height / 2.0 + 14.0,
                    &region.role,
                    &ts(family, fonts.badge, None, &accent, Some("end")),
                );
            }
        }
    }
    w.close();
    Ok(w.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::memorymap::parse_memory_map_dsl;

    fn render(source: &str, options: &RenderOptions) -> String {
        let parsed = parse_memory_map_dsl(source, 0, 1).unwrap();
        render_memory_map_from_parse(&parsed, options).unwrap()
    }

    #[test]
    fn addresses_are_padded_upper_case_hex() {
        assert_eq!(format_hex(255.0, 4), "0x00FF");
        assert_eq!(format_hex(f64::from(0x2000_0000), 8), "0x20000000");
        assert_eq!(format_hex(0x1_0000_0000u64 as f64, 4), "0x100000000");
        let regions = parse_memory_map_dsl("[0x0-0xfffff] a", 0, 1)
            .unwrap()
            .regions;
        assert_eq!(hex_width(&regions), 5);
        let regions = parse_memory_map_dsl("[0x0-0xff] a", 0, 1).unwrap().regions;
        assert_eq!(hex_width(&regions), 4);
    }

    #[test]
    fn bands_run_from_high_to_low_with_gaps() {
        let regions = parse_memory_map_dsl(
            "[0x0-0xff] low\n[0x1000-0x10ff] high\n[0x100-0x1ff] mid",
            0,
            1,
        )
        .unwrap()
        .regions;
        let bands = to_bands(&regions);
        let summary: Vec<String> = bands
            .iter()
            .map(|b| match b {
                Band::Region { region, .. } => region.label.clone(),
                Band::Gap { start, end } => format!("gap {start}-{end}"),
            })
            .collect();
        assert_eq!(summary, ["high", "gap 512-4095", "mid", "low"]);
    }

    #[test]
    fn the_svg_has_regions_gaps_and_the_caption() {
        let options = RenderOptions {
            standalone: true,
            bands: false,
            id_prefix: "m-".into(),
            ..RenderOptions::default()
        };
        let svg = render(
            "title: Map\n[0x0-0xff] low @fixed role=rom\n[0x1000-0x10ff] high @accent role=ram",
            &options,
        );
        assert!(svg.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" id=\"m-memorymap\" viewBox=\"0 0 1200 "
        ));
        assert!(svg.contains("aria-label=\"Map\""));
        assert!(svg.contains("data-memory-gap=\"0x0100-0x0FFF\""));
        assert!(svg.contains("data-memory-region=\"high\""));
        assert!(svg.contains("fill=\"#eceef2\""));
        assert!(svg.contains(">gap 0x0100\u{2013}0x0FFF</text>"));
        assert!(svg.contains("address axis vertical"));
        // No title or description bands without `bands`.
        assert!(!svg.contains(">Map</text>"));
        let with_bands = render(
            "title: Map\nmeta: m\n[0x0-0xff] low",
            &RenderOptions::default(),
        );
        assert!(with_bands.contains(">Map</text>"));
        assert!(with_bands.contains(">m</text>"));
    }

    #[test]
    fn a_taller_header_moves_the_bands_down() {
        let plain = render(
            "[0x0-0xff] a",
            &RenderOptions {
                bands: false,
                ..RenderOptions::default()
            },
        );
        let banded = render("[0x0-0xff] a", &RenderOptions::default());
        let height = |svg: &str| {
            let at = svg.find("viewBox=\"0 0 1200 ").unwrap() + "viewBox=\"0 0 1200 ".len();
            svg[at..].split('"').next().unwrap().parse::<f64>().unwrap()
        };
        assert!(height(&banded) > height(&plain));
    }
}
