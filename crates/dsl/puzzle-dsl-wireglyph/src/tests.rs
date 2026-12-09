//! Tests of the entry points: what `puzzle-dsl` gets from a [`Request`].

use puzzle_diag::{Diagnostics, Severity};
use puzzle_dsl_core::{Options, Output, PacketWidth, Palette, Rendered, Request, Svg, Want};
use std::fmt::Write as _;

use super::*;

const PACKET: &str = "title: Basic Packet\nmeta: Two fields\ncols: 8\nwrap: none\nruler: byte\ndiagramRenderer: svg-parity\n\nB1-4: Source = 0x1F @accent role=src\nB5-8: Target @data role=dst";

fn request<'a>(source: &'a str, options: &'a Options, id_prefix: &'a str) -> Request<'a> {
    Request {
        source,
        files: &[],
        options,
        id_prefix,
        want: Want::Svg,
    }
}

fn svgs(rendered: Rendered) -> Vec<Svg> {
    match rendered.output {
        Output::Svg(svgs) => svgs,
        Output::Html(_) => panic!("HTML from a Wireglyph renderer"),
    }
}

fn error_lines(diagnostics: &Diagnostics) -> Vec<(String, u32, String)> {
    diagnostics
        .iter()
        .map(|d| {
            (
                d.code.to_owned(),
                d.span.as_ref().map_or(0, |s| s.line),
                d.message.clone(),
            )
        })
        .collect()
}

#[test]
fn a_packet_is_drawn_with_the_palette_fonts_and_page_size() {
    let options = Options::default();
    let rendered = render_packet(&request(PACKET, &options, "")).unwrap();
    assert!(rendered.warnings.is_empty());
    let pages = svgs(rendered);
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!(page.alt, "Basic Packet");
    // 160 mm is 604.72 px at 96 dpi.
    assert!(
        (page.width - 160.0 / 25.4 * 96.0).abs() < 1e-9,
        "{}",
        page.width
    );
    assert!(page.height > 0.0);
    let colors = options.palette.packet_colors();
    for color in [
        colors.field_bg,
        colors.border,
        colors.text,
        colors.accent,
        colors.connector,
    ] {
        assert!(page.xml.contains(&color.to_hex()), "{}", color.to_hex());
    }
    assert!(
        page.xml
            .contains("font-family=\"'Intel One Mono','Noto Sans Mono CJK JP',monospace\"")
    );
    assert!(
        page.xml
            .contains("font-family:'Intel One Mono','Noto Sans Mono CJK JP',monospace;")
    );
    for forbidden in ["var(", "color-mix(", "rgba(", "@import", "http://fonts"] {
        assert!(!page.xml.contains(forbidden), "{forbidden}");
    }
    // Neither the title band nor the description band is drawn.
    assert!(!page.xml.contains(">Basic Packet</text>"));
    assert!(!page.xml.contains(">Two fields</text>"));
    assert!(page.xml.contains("aria-label=\"Basic Packet page 1\""));
}

#[test]
fn the_page_size_and_font_sizes_follow_the_options() {
    let mut options = Options::default();
    options.packet.body_width_mm = 120.0;
    let narrow = svgs(render_packet(&request(PACKET, &options, "")).unwrap());
    assert!((narrow[0].width - 120.0 / 25.4 * 96.0).abs() < 1e-9);
    // The same print size is a larger font in a narrower drawing scale.
    let wide = svgs(render_packet(&request(PACKET, &Options::default(), "")).unwrap());
    let size_of = |xml: &str| {
        let at = xml.find("font-size=\"").unwrap() + "font-size=\"".len();
        xml[at..].split('"').next().unwrap().parse::<f64>().unwrap()
    };
    assert!(size_of(&narrow[0].xml) > size_of(&wide[0].xml));
    // `fixed` and `available` draw the same standalone SVG.
    let mut fixed = Options::default();
    fixed.packet.width = PacketWidth::Fixed;
    assert_eq!(
        svgs(render_packet(&request(PACKET, &fixed, "")).unwrap())[0].xml,
        wide[0].xml
    );
    options.packet.font_sizes.label = 14.0;
    assert!(render_packet(&request(PACKET, &options, "")).is_ok());
}

#[test]
fn an_id_prefix_reaches_every_id_and_reference() {
    let options = Options::default();
    let source =
        "title: T\ncols: 8\nwrap: none\nB1-8: A @data role=a\n  bits:\n    b0: x @data role=x";
    let page = &svgs(render_packet(&request(source, &options, "f1-")).unwrap())[0];
    assert!(page.xml.contains("id=\"f1-packet-p1\""));
    assert!(page.xml.contains("<marker id=\"f1-pkt-arrow\""));
    assert!(page.xml.contains("marker-end=\"url(#f1-pkt-arrow)\""));
    let plain = &svgs(render_packet(&request(source, &options, "")).unwrap())[0];
    assert!(!plain.xml.contains(" id=\"packet-p1\""));
    assert!(plain.xml.contains("<marker id=\"pkt-arrow\""));
    // Every `url(#...)` points at an id that exists.
    for url in page.xml.split("url(#").skip(1) {
        let id = url.split(')').next().unwrap();
        assert!(page.xml.contains(&format!("id=\"{id}\"")), "{id}");
    }
}

#[test]
fn a_mermaid_style_header_line_is_accepted_and_keeps_line_numbers() {
    let options = Options::default();
    let with_header = format!("packet-beta\n{PACKET}");
    let a = svgs(render_packet(&request(&with_header, &options, "")).unwrap());
    let b = svgs(render_packet(&request(PACKET, &options, "")).unwrap());
    assert_eq!(a[0].alt, b[0].alt);
    assert_eq!(a[0].width, b[0].width);
    let bad = "%% note\npacket\ntitle: T\ncols: 8\nB1-4: A @data role=a\nB6-8: B @data role=b";
    let err = render_packet(&request(bad, &options, "")).unwrap_err();
    assert_eq!(
        error_lines(&err),
        [(
            "PKT_E304".to_owned(),
            6,
            "Byte range gap: expected B5 but found B6-8".to_owned()
        )]
    );
}

#[test]
fn packet_errors_keep_the_original_codes_lines_and_messages() {
    let options = Options::default();
    let source = "title: T\ncols: 8\nB1-4: A @data role=a\n  colour: red\nB5-8: B @data role=b";
    let err = render_packet(&request(source, &options, "")).unwrap_err();
    assert_eq!(
        error_lines(&err),
        [(
            "PKT_E313".to_owned(),
            4,
            "Unknown field key: colour".to_owned()
        )]
    );
    let source = "title: T\ncols: 8\nB1-4: A role=a\nB1-8: B @data role=b";
    let err = render_packet(&request(source, &options, "")).unwrap_err();
    let codes: Vec<_> = err.iter().map(|d| (d.code, d.severity)).collect();
    assert_eq!(
        codes,
        [("PKT_E303", Severity::Error), ("PKT_E310", Severity::Error)]
    );
    assert!(err.has_errors());
}

#[test]
fn warnings_come_back_with_the_result() {
    let options = Options::default();
    let label = "L".repeat(31);
    let source = format!("title: T\ncols: 8\nB1-8: {label} @data role=a");
    let rendered = render_packet(&request(&source, &options, "")).unwrap();
    let warnings: Vec<_> = rendered
        .warnings
        .iter()
        .map(|d| (d.code, d.severity, d.span.as_ref().map(|s| s.line)))
        .collect();
    assert_eq!(warnings, [("PKT_W202", Severity::Warning, Some(3))]);
}

#[test]
fn a_tall_packet_becomes_several_pages_that_share_the_title() {
    let options = Options::default();
    let mut source = String::from("title: Long\ncols: 256\nwrap: 16\n");
    for i in 0..16 {
        let _ = writeln!(source, "B{}-{}: F{i} @data role=f", i * 16 + 1, i * 16 + 16);
    }
    let pages = svgs(render_packet(&request(&source, &options, "")).unwrap());
    assert!(pages.len() > 1, "{}", pages.len());
    assert!(pages.iter().all(|p| p.alt == "Long"));
    for (i, page) in pages.iter().enumerate() {
        assert!(
            page.xml
                .contains(&format!("aria-label=\"Long page {}\"", i + 1))
        );
    }
    // A page never exceeds the body height of the theme (239 mm).
    let limit = 239.0 / 25.4 * 96.0;
    assert!(
        pages.iter().all(|p| p.height <= limit + 1e-6),
        "{:?}",
        pages.iter().map(|p| p.height).collect::<Vec<_>>()
    );
}

#[test]
fn a_register_map_has_bit_labels_and_an_alt_only_with_a_title() {
    let options = Options::default();
    let source =
        "registermap\ntitle: Control\nwidth: 8\n[7:4] HI @accent role=hi\n[0] LO @data role=lo";
    let page = &svgs(render_register_map(&request(source, &options, "r-")).unwrap())[0];
    assert_eq!(page.alt, "Control");
    assert!(page.xml.contains(">7:4</text>"));
    assert!(page.xml.contains(">0</text>"));
    assert!(page.xml.contains("id=\"r-packet-p1\""));
    let untitled = "width: 8\n[7:0] ALL";
    let page = &svgs(render_register_map(&request(untitled, &options, "")).unwrap())[0];
    assert_eq!(page.alt, "");
}

#[test]
fn register_errors_are_located_from_the_start_of_the_fence() {
    let options = Options::default();
    let source = "registermap\nwidth: 8\n[7:0] OK\nbogus line";
    let err = render_register_map(&request(source, &options, "")).unwrap_err();
    assert_eq!(
        error_lines(&err),
        [(
            "WG_E_REGISTER_FIELD".to_owned(),
            4,
            "invalid field line: bogus line".to_owned()
        )]
    );
    let err = render_register_map(&request("width: 8\n[9:0] X", &options, "")).unwrap_err();
    assert_eq!(
        error_lines(&err),
        [(
            "WG_E_REGISTER_RANGE".to_owned(),
            2,
            "bit range [9:0] exceeds width 8".to_owned()
        )]
    );
}

#[test]
fn a_memory_map_has_one_svg_with_bands_and_the_title_as_alt() {
    let options = Options::default();
    let source = "memorymap\ntitle: Address map\n[0x0-0x3fff] ROM @fixed role=rom\n[0x20000000-0x2003ffff] RAM @accent role=ram";
    let page = &svgs(render_memory_map(&request(source, &options, "m-")).unwrap())[0];
    assert_eq!(page.alt, "Address map");
    assert!(page.xml.contains("id=\"m-memorymap\""));
    assert!(page.xml.contains("data-memory-region=\"RAM\""));
    assert!(page.xml.contains("data-memory-gap="));
    assert!((page.width - 160.0 / 25.4 * 96.0).abs() < 1e-9);
    assert!(!page.xml.contains(">Address map</text>"));
    let err =
        render_memory_map(&request("memorymap\n[0-1] a\nnonsense", &options, "")).unwrap_err();
    assert_eq!(
        error_lines(&err),
        [(
            "WG_E_MEMORY_REGION".to_owned(),
            3,
            "invalid region line: nonsense".to_owned()
        )]
    );
}

#[test]
fn rendering_is_deterministic_and_pure() {
    let options = Options::default();
    let a = render_packet(&request(PACKET, &options, "x-")).unwrap();
    let b = render_packet(&request(PACKET, &options, "x-")).unwrap();
    assert_eq!(a.output, b.output);
}

#[test]
fn a_different_palette_changes_only_colours() {
    let default = Options::default();
    let dark = Options {
        palette: Palette::golden(),
        ..Options::default()
    };
    let a = &svgs(render_packet(&request(PACKET, &default, "")).unwrap())[0];
    let b = &svgs(render_packet(&request(PACKET, &dark, "")).unwrap())[0];
    assert_eq!(a.height, b.height);
    let strip = |xml: &str| {
        let mut out = String::new();
        let mut rest = xml;
        while let Some(at) = rest.find('#') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let hex = rest[1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .count();
            rest = &rest[1 + hex..];
            out.push('#');
        }
        out.push_str(rest);
        out
    };
    // Marker ids start with `#` in `url(#...)`: both sides strip them alike.
    assert_eq!(strip(&a.xml), strip(&b.xml));
}

#[test]
fn the_lower_level_functions_keep_the_original_defaults() {
    let options = RenderOptions::default();
    let svg = render_packet_svg(PACKET, &options).unwrap();
    // Original defaults: 180 mm wide, the grey palette and the bands.
    assert!(svg.contains("width=\"180mm\""));
    assert!(svg.contains("#e8eaef"));
    assert!(svg.contains(">Basic Packet</text>"));
    let (pages, warnings) = render_packet_svg_pages(PACKET, &options).unwrap();
    assert_eq!(pages.len(), 1);
    assert!(warnings.is_empty());
    assert_eq!(render_wireglyph_svg(PACKET, &options).unwrap(), svg);
    let register = "register\nwidth: 8\n[7:0] ALL";
    assert_eq!(
        render_wireglyph_svg(register, &options).unwrap(),
        render_register_map_svg(register, &options).unwrap()
    );
    let memory = "memorymap\n[0-1] a";
    assert_eq!(
        render_wireglyph_svg(memory, &options).unwrap(),
        render_memory_map_svg(memory, &options).unwrap()
    );
}

#[test]
fn the_stage_analysis_reports_what_each_stage_found() {
    let analysis = analyze_packet("title: T\ncols: 8\nB1-4: A @data role=a");
    assert!(analysis.parse.is_empty());
    assert_eq!(analysis.validate.len(), 1);
    assert_eq!(analysis.validate[0].code, "PKT_E304");
    assert!(analysis.diagram.is_none());
    let analysis = analyze_packet(PACKET);
    assert!(analysis.validate.is_empty());
    assert!(analysis.diagram.is_some());
    // A packet with an empty detail range parses and validates but cannot be adapted.
    let analysis = analyze_packet(
        "title: T\ncols: 1\nB1: A @data role=a\n  detailRange:\n  bits:\n    b0: x @data role=x",
    );
    assert!(analysis.diagram.is_none());
    assert_eq!(analysis.failure.unwrap().message, "Invalid byte range \"\"");
}

#[test]
fn text_that_cannot_fit_a_cell_fails_with_the_plain_render_code() {
    // Twelve columns of a 1160-unit drawing leave a cell too narrow for the 6.7 units a glyph needs
    // only when the content box is absurdly small.
    let mut options = Options::default();
    options.packet.body_width_mm = 1.0;
    let err = render_packet(&request(PACKET, &options, "")).unwrap_err();
    assert!(err.iter().all(|d| d.severity == Severity::Error));
}

#[test]
fn a_label_font_below_the_floor_is_reported_with_its_code() {
    let mut options = Options::default();
    options.packet.font_sizes.label = 3.0;
    let err = render_packet(&request(PACKET, &options, "")).unwrap_err();
    let first = err.iter().next().unwrap();
    assert_eq!(first.code, "PKT_E_MIN_FONT");
}
