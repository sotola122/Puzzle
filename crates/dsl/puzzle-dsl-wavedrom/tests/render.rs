//! Structure and stability of the rendered SVGs, one test per property.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

mod common;

use common::{FIXTURES, attributes, document, fixture, render, render_fixture, texts};
use puzzle_dsl_core::{Color, Fonts, Palette, Request, Svg, Want};
use puzzle_dsl_wavedrom::Settings;

fn xml(name: &str) -> String {
    render_fixture(name).xml
}

#[test]
fn every_fixture_is_a_valid_svg_of_the_declared_size() {
    for name in FIXTURES {
        let svg = render_fixture(name);
        assert!(svg.xml.starts_with("<svg "), "{name}");
        assert!(svg.xml.ends_with("</svg>"), "{name}");
        assert!(svg.width > 0.0 && svg.height > 0.0, "{name}");
        assert_eq!(svg.alt, "", "{name}: WaveDrom has no title");

        let tree = usvg::Tree::from_str(&svg.xml, &usvg::Options::default())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(f64::from(tree.size().width()), svg.width, "{name}");
        assert_eq!(f64::from(tree.size().height()), svg.height, "{name}");
    }
}

#[test]
fn every_fixture_has_a_stable_snapshot() {
    for name in FIXTURES {
        insta::assert_snapshot!(*name, xml(name));
    }
}

#[test]
fn rendering_is_deterministic() {
    for name in FIXTURES {
        assert_eq!(render_fixture(name), render_fixture(name), "{name}");
    }
}

#[test]
fn nothing_needs_css_or_the_network() {
    for name in FIXTURES {
        let xml = xml(name);
        for forbidden in [
            "var(",
            "color-mix",
            "rgba(",
            "rgb(",
            "@import",
            "<style",
            "href=\"http",
            "url(http",
        ] {
            assert!(!xml.contains(forbidden), "{name}: {forbidden}");
        }
        for colour in attributes(&xml, "fill")
            .into_iter()
            .chain(attributes(&xml, "stroke"))
        {
            let ok = colour == "none"
                || colour.starts_with("url(#")
                || (colour.len() == 7
                    && colour.starts_with('#')
                    && colour[1..]
                        .chars()
                        .all(|c| matches!(c, '0'..='9' | 'a'..='f')));
            assert!(ok, "{name}: {colour}");
        }
    }
}

#[test]
fn text_uses_the_font_stack_of_the_document() {
    let stack = Fonts::default().body_stack();
    for name in FIXTURES {
        let xml = xml(name);
        let families = attributes(&xml, "font-family");
        assert!(!families.is_empty(), "{name}");
        assert!(
            families.iter().all(|family| *family == stack),
            "{name}: {families:?}"
        );
    }
}

#[test]
fn wave_characters_are_drawn() {
    let xml = xml("waves");
    let names = texts(&xml);
    for name in [
        "pclk", "nclk", "Pclk", "Nclk", "level", "hold", "x/z", "data", "gap", "up/down", "boxes",
    ] {
        assert!(names.iter().any(|text| text == name), "{name}");
    }
    // Data labels A B C, in cycles 2, 4 and 6.
    assert_eq!(
        names
            .iter()
            .filter(|text| ["A", "B", "C"].contains(&text.as_str()))
            .count(),
        3
    );
    // Definitions exist exactly for the features that are used: marked clocks, gaps, unknowns.
    for id in ["pei", "nei", "gap", "x-bg", "cl"] {
        assert!(xml.contains(&format!("id=\"{id}\"")), "{id}");
    }
    // The fills of the boxes 2..9 are the palette's tints, not wavedrom's pastel colours.
    for fill in Palette::blueprint().wavedrom_colors().backgrounds {
        assert!(xml.contains(&format!("fill=\"{fill}\"")), "{fill}");
    }
    for pastel in [
        "#f7f7a1", "#f9d49f", "#addeff", "#acd5b6", "#a4abe1", "#e8a8f0", "#fbdada",
    ] {
        assert!(!xml.contains(pastel), "{pastel}");
    }
    // Eleven lanes, every one with its own group.
    assert_eq!(xml.matches("text-anchor=\"end\"").count(), 11);
}

#[test]
fn definitions_are_only_written_when_used() {
    let xml = render(r#"{signal: [{wave: "01"}]}"#, &document()).xml;
    for id in ["pei", "nei", "gap", "x-bg"] {
        assert!(!xml.contains(&format!("id=\"{id}\"")), "{id}");
    }
}

#[test]
fn data_labels_follow_their_lane_and_may_run_out() {
    let names = texts(&xml("data-labels"));
    assert_eq!(
        names,
        [
            "addr", "0x10", "0x20", "wdata", "write", "read", "short", "a", "b", "boxed", "idle",
            "run", "stop"
        ]
    );
}

#[test]
fn groups_are_labelled_and_drawn_in_the_accent_colour() {
    let xml = xml("groups");
    // The outer label comes after the inner one; the blank lane has no name; the group without a
    // label draws a bracket only.
    assert_eq!(texts(&xml)[..2], ["inner", "bus"]);
    assert!(!texts(&xml).iter().any(std::string::String::is_empty));
    let accent = Palette::blueprint().accent.to_hex();
    assert!(
        xml.matches(&format!("stroke=\"{accent}\"")).count() >= 3,
        "three brackets"
    );
}

#[test]
fn edges_draw_labels_nodes_and_arrows_in_the_accent_colour() {
    let xml = xml("edges");
    let names = texts(&xml);
    for label in ["rise", "slow", "wait", "span"] {
        assert!(names.iter().any(|text| text == label), "{label}");
    }
    // Lower-case nodes are shown on the wave, upper-case ones would be hidden.
    for node in ["a", "b", "c", "d", "e"] {
        assert!(names.iter().any(|text| text == node), "{node}");
    }
    let accent = Palette::blueprint().accent.to_hex();
    assert!(xml.contains(&format!("stroke=\"{accent}\"")));
    assert!(xml.contains(&format!("fill=\"{accent}\"")), "arrow heads");
}

#[test]
fn upper_case_nodes_are_not_shown() {
    let names = texts(
        &render(
            r#"{signal: [{wave: "01", node: ".A"}, {wave: "01", node: ".b"}], edge: ["A->b"]}"#,
            &document(),
        )
        .xml,
    );
    assert!(names.iter().any(|text| text == "b"));
    assert!(!names.iter().any(|text| text == "A"));
}

#[test]
fn head_and_foot_carry_text_and_cycle_numbers() {
    let names = texts(&xml("head-foot"));
    assert_eq!(names[0], "Timing of a transfer");
    // head: tick 0 every 2 over 7 cycles; foot: tock 1 every cycle.
    assert_eq!(names[1..5], ["0", "2", "4", "6"]);
    assert_eq!(names[5..7], ["clk", "en"]);
    assert_eq!(names[7], "End of the transfer");
    assert_eq!(names[8..], ["1", "2", "3", "4", "5", "6", "7"]);
}

#[test]
fn hscale_widens_every_cycle() {
    let scaled = render_fixture("hscale");
    let plain = render(
        &fixture("hscale").replace("hscale: 2", "hscale: 1"),
        &document(),
    );
    assert_eq!(
        scaled.width - plain.width,
        6.0 * 40.0,
        "six cycles, 40 px each"
    );
    assert_eq!(scaled.height, plain.height);
}

#[test]
fn hscale_zero_is_one() {
    let zero = render(
        r#"{signal: [{wave: "01"}], config: {hscale: 0}}"#,
        &document(),
    );
    let one = render(
        r#"{signal: [{wave: "01"}], config: {hscale: 1}}"#,
        &document(),
    );
    assert_eq!(zero, one);
}

#[test]
fn period_stretches_a_lane_and_phase_does_not_widen_the_diagram() {
    // x2 is `p...` with period 2: eight cycles, as wide as the eight character lanes.
    let svg = render_fixture("phase-period");
    let reference = render(
        r#"{signal: [{name: "ref", wave: "p......."}]}"#,
        &document(),
    );
    let wide = render(
        r#"{signal: [{name: "ref", wave: "p......."}, {name: "x2", wave: "p...", period: 2}]}"#,
        &document(),
    );
    assert_eq!(wide.width, reference.width);
    assert_eq!(svg.width, wide.width.max(svg.width));
}

#[test]
fn names_are_right_aligned_in_a_column_as_wide_as_the_widest_name() {
    let xml = xml("japanese");
    // Longest name: クロック, four full-width characters of 15 px.
    assert!(
        xml.contains("translate(60,10)\"><text text-anchor=\"end\""),
        "{xml}"
    );
    let names = texts(&xml);
    for text in [
        "クロック",
        "出力1",
        "状態",
        "要求",
        "割り込み",
        "遷移",
        "待機 → 測定 → 完了",
    ] {
        assert!(names.iter().any(|name| name == text), "{text}");
    }
}

#[test]
fn a_wider_cjk_name_widens_the_diagram_by_exactly_its_text_width() {
    let ascii = render(r#"{signal: [{name: "ab", wave: "0"}]}"#, &document());
    let cjk = render(r#"{signal: [{name: "あいう", wave: "0"}]}"#, &document());
    // "ab" is ceil(2 * 1139 * 1.05 / 2048 * 15) = 18 px, "あいう" is 45 px.
    assert_eq!(cjk.width - ascii.width, 45.0 - 18.0);
}

#[test]
fn special_characters_are_escaped() {
    let svg = render(
        r#"{signal: [{name: "<&\">'", wave: "0=1", data: ["<&>\""], node: "a.b"}],
            edge: ["a->b <&>"], head: {text: "<h&>"}, foot: {text: "'\""}}"#,
        &document(),
    );
    assert!(usvg::Tree::from_str(&svg.xml, &usvg::Options::default()).is_ok());
    let names = texts(&svg.xml);
    assert!(
        names
            .iter()
            .any(|text| text == "&lt;&amp;\"&gt;'" || text == "&lt;&amp;&quot;&gt;'"),
        "{names:?}"
    );
    assert!(!svg.xml.contains("<&"), "unescaped markup in {names:?}");
}

#[test]
fn a_repeated_level_is_a_glitch_and_a_dot_is_a_hold() {
    let repeated = render(r#"{signal: [{wave: "00"}]}"#, &document()).xml;
    let held = render(r#"{signal: [{wave: "0."}]}"#, &document()).xml;
    assert!(repeated.contains("l3,-10l3,10"), "{repeated}");
    assert!(!held.contains("l3,-10"));
    let high = render(r#"{signal: [{wave: "11"}]}"#, &document()).xml;
    assert!(high.contains("l3,10l3,-10"), "{high}");
}

#[test]
fn a_repeated_x_is_one_hatched_area() {
    let repeated = render(r#"{signal: [{wave: "xxx"}]}"#, &document());
    let held = render(r#"{signal: [{wave: "x.."}]}"#, &document());
    assert_eq!(repeated, held);
    let boxes = render(r#"{signal: [{wave: "==="}]}"#, &document());
    assert_ne!(
        boxes.xml,
        render(r#"{signal: [{wave: "=.."}]}"#, &document()).xml
    );
}

#[test]
fn high_and_low_markers_mark_the_edge_even_when_the_level_stays() {
    let xml = xml("repeats");
    assert_eq!(xml.matches("xlink:href=\"#pei\"").count(), 2, "H, H");
    assert_eq!(xml.matches("xlink:href=\"#nei\"").count(), 3, "L, L, L");
}

#[test]
fn colours_follow_the_palette_roles() {
    let color = |hex: &str| Color::parse(hex).unwrap();
    let palette = Palette::from_tokens(
        color("#112233"),
        color("#445566"),
        color("#778899"),
        color("#aabbcc"),
        color("#ddeeff"),
    );
    let settings = Settings::for_document(&palette, &Fonts::default(), "");
    let waves = render(&fixture("waves"), &settings).xml;
    assert!(
        waves.contains("stroke=\"#112233\""),
        "signal strokes are ink"
    );
    assert!(waves.contains("fill=\"#112233\""), "signal names are ink");
    assert!(waves.contains("stroke=\"#778899\""), "grid lines are faint");
    assert!(!waves.contains("#000000"), "no black is left");
    let head = render(&fixture("head-foot"), &settings).xml;
    assert!(head.contains("fill=\"#445566\""), "cycle numbers are muted");
    let edges = render(&fixture("edges"), &settings).xml;
    assert!(edges.contains("stroke=\"#aabbcc\""), "edges are accent");
    assert!(!edges.contains("#ddeeff"), "accent2 is not used");
}

#[test]
fn the_default_settings_are_the_wavedrom_cli_look() {
    let xml = render(&fixture("head-foot"), &Settings::default()).xml;
    assert!(xml.contains("font-family=\"Helvetica\""));
    assert!(xml.contains("fill=\"#aaaaaa\""), "muted cycle numbers");
    assert!(xml.contains("stroke=\"#888888\""), "grey grid");
}

#[test]
fn ids_and_their_references_get_the_prefix() {
    let source = fixture("waves");
    let plain = render(&source, &document()).xml;
    let prefixed = render(
        &source,
        &Settings::for_document(&Palette::blueprint(), &Fonts::default(), "wd 1/"),
    )
    .xml;
    let plain_ids = attributes(&plain, "id");
    assert_eq!(plain_ids, ["x-bg", "pei", "nei", "gap", "cl"]);
    let ids = attributes(&prefixed, "id");
    assert_eq!(ids, ["wd1x-bg", "wd1pei", "wd1nei", "wd1gap", "wd1cl"]);
    // Every reference points to a defined id.
    let mut references: Vec<&str> = attributes(&prefixed, "xlink:href")
        .into_iter()
        .map(|reference| reference.trim_start_matches('#'))
        .collect();
    references.extend(
        prefixed
            .split("url(#")
            .skip(1)
            .map(|rest| rest.split(')').next().unwrap()),
    );
    assert_ne!(references, [] as [&str; 0]);
    for reference in references {
        assert!(ids.contains(&reference), "{reference} is not defined");
    }
}

#[test]
fn the_request_entry_point_uses_the_palette_fonts_and_prefix_of_the_request() {
    let options = puzzle_dsl_core::Options::default();
    let source = fixture("groups");
    let request = Request {
        source: &source,
        files: &[],
        options: &options,
        id_prefix: "g-",
        want: Want::Svg,
    };
    let rendered = puzzle_dsl_wavedrom::render(&request).unwrap();
    assert!(rendered.warnings.is_empty());
    let puzzle_dsl_core::Output::Svg(svgs) = rendered.output else {
        panic!("SVG expected")
    };
    let expected = render(
        &source,
        &Settings::for_document(&options.palette, &options.fonts, "g-"),
    );
    assert_eq!(svgs, vec![expected]);
    // Want::Html changes nothing: WaveDrom only draws SVG.
    let html = Request {
        want: Want::Html,
        ..request
    };
    assert!(matches!(
        puzzle_dsl_wavedrom::render(&html).unwrap().output,
        puzzle_dsl_core::Output::Svg(_)
    ));
}

#[test]
fn upstream_test_inputs_still_render() {
    let root = format!(
        "{}/vendor/wavedrom/upstream-tests",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut count = 0;
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "json5") {
                let source = std::fs::read_to_string(&path).unwrap();
                let svg: Svg = render(&source, &document());
                assert!(svg.width > 0.0, "{}", path.display());
                count += 1;
            }
        }
    }
    assert!(count >= 20, "{count} upstream inputs");
}

#[test]
fn the_page_shows_through_a_document_diagram_but_lines_are_still_masked() {
    let palette = Palette::from_tokens_on(
        Color::parse("#fffff0").unwrap(),
        Color::parse("#111111").unwrap(),
        Color::parse("#222222").unwrap(),
        Color::parse("#333333").unwrap(),
        Color::parse("#444444").unwrap(),
        Color::parse("#555555").unwrap(),
    );
    let settings = Settings::for_document(&palette, &Fonts::default(), "");
    let gaps = render(&fixture("waves"), &settings).xml;
    assert!(!gaps.contains("width=\"100%\""), "no background rectangle");
    assert!(
        gaps.contains("fill=\"#fffff0\""),
        "the gap mask is the page colour"
    );
    let edges = render(&fixture("edges"), &settings).xml;
    assert!(
        edges.contains("fill=\"#fffff0\""),
        "edge labels are masked with the page colour"
    );

    let cli = render(&fixture("waves"), &Settings::default()).xml;
    assert!(cli.contains("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>"));
}

#[test]
fn a_long_heading_widens_the_diagram_instead_of_being_cut_off() {
    let long = "あ".repeat(40);
    let short = render(r#"{signal: [{wave: "01"}]}"#, &document());
    for part in [
        format!(r#"head: {{text: "{long}"}}"#),
        format!(r#"foot: {{text: "{long}"}}"#),
    ] {
        let svg = render(
            &format!(r#"{{signal: [{{wave: "01"}}], {part}}}"#),
            &document(),
        );
        // Forty full-width characters of 15 px, between the left and right padding.
        assert_eq!(svg.width, 6.0 + 40.0 * 15.0 + 8.0, "{part}");
        assert!(svg.width > short.width);
    }
    // The text is centred on the widened figure.
    let svg = render(
        &format!(r#"{{signal: [{{wave: "01"}}], foot: {{text: "{long}"}}}}"#),
        &document(),
    );
    assert!(svg.xml.contains("<text x=\"306\" "), "{}", svg.xml);
}
