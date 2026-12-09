//! Behaviour that does not depend on the golden files: routing, diagnostics, parsers, the
//! `Request` adapter and the SVG contract of `puzzle-dsl` (resolved colours, id prefix).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_dsl_core::{Options, Output, Palette, Request, Want};
use puzzle_dsl_mermaid::detect::{
    DiagramType, detect_diagram_type, first_keyword_line, is_wireglyph_source,
};
use puzzle_dsl_mermaid::graph::parser::parse_mermaid;
use puzzle_dsl_mermaid::graph::types::{EdgeStyle, NodeShape};
use puzzle_dsl_mermaid::{MermaidOptions, codes, render, render_svg};

const INPUTS: [&str; 14] = [
    "flowchart-ble-connection-topology",
    "flowchart-ci-release-pipeline",
    "own-flowchart-shapes",
    "state-power-modes",
    "own-state-composite",
    "sequence-mqtt-command-ack",
    "own-sequence-blocks",
    "class-firmware-hal",
    "er-device-fleet",
    "swimlane-basic",
    "swimlane-ble-connect-notify",
    "xychart-heap-watermark",
    "xychart-rssi-over-time",
    "own-xychart-combined",
];

fn input(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/inputs/{name}.mmd",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("input")
}

fn codes_of(result: Result<String, puzzle_diag::Diagnostics>) -> Vec<(&'static str, String)> {
    result
        .expect_err("an error")
        .iter()
        .map(|d| (d.code, d.message.clone()))
        .collect()
}

#[test]
fn ids_get_the_prefix_and_every_reference_resolves() {
    for name in INPUTS {
        let options = MermaidOptions {
            id_prefix: "f12-".to_owned(),
            ..MermaidOptions::default()
        };
        let svg = render_svg(&input(name), &options).expect("render");
        let ids: Vec<&str> = svg
            .split(" id=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        for id in &ids {
            assert!(id.starts_with("f12-"), "{name}: id {id} has no prefix");
        }
        for reference in svg
            .split("url(#")
            .skip(1)
            .filter_map(|s| s.split(')').next())
        {
            assert!(
                ids.contains(&reference),
                "{name}: dangling reference {reference}"
            );
        }
    }
}

#[test]
fn without_a_prefix_the_ids_are_the_originals() {
    let svg = render_svg("graph TD\n  A --> B", &MermaidOptions::default()).expect("render");
    assert!(svg.contains("id=\"arrowhead\"") && svg.contains("url(#arrowhead)"));
}

#[test]
fn the_request_adapter_draws_transparent_with_the_palette_and_fonts() {
    let options = Options {
        palette: Palette::blueprint(),
        ..Options::default()
    };
    let request = Request {
        source: "graph LR\n  A[One] --> B[Two]",
        files: &[],
        options: &options,
        id_prefix: "",
        want: Want::Svg,
    };
    let rendered = render(&request).expect("render");
    let Output::Svg(svgs) = rendered.output else {
        panic!("svg expected");
    };
    let svg = &svgs[0];
    assert!(svg.width > 0.0 && svg.height > 0.0 && svg.alt.is_empty());
    assert!(!svg.xml.contains("style=\"background"), "transparent");
    assert!(svg.xml.contains("'Inter','Noto Sans CJK JP',sans-serif"));
    assert!(
        svg.xml.contains(&options.palette.surface.to_hex()),
        "node fill is the palette's surface"
    );
    assert!(!svg.xml.contains("@import") && !svg.xml.contains("http://fonts"));
}

#[test]
fn an_opaque_render_paints_the_background() {
    let svg = render_svg("graph TD\n  A --> B", &MermaidOptions::default()).expect("render");
    assert!(svg.contains("style=\"background:#ffffff\""));
}

#[test]
fn packet_sources_are_routed_to_wireglyph() {
    for (source, kind) in [
        ("packet-beta\n0-7: a", "packet-beta"),
        ("%% c\npacket\ncols: 8", "packet"),
        ("registermap\nwidth: 32", "registermap"),
        ("memory_map\ncols: 8", "memorymap"),
        ("# t\ncols: 8\nB0: x", "packet"),
    ] {
        let got = codes_of(render_svg(source, &MermaidOptions::default()));
        assert_eq!(
            got,
            vec![(
                codes::BM_E_ROUTE_WIREGYPH,
                format!("{kind} diagrams are rendered by @sotola122/wireglyph")
            )],
            "{source:?}"
        );
    }
}

#[test]
fn detection_follows_the_original() {
    assert_eq!(first_keyword_line("\n%% x\n  graph TD "), "graph TD");
    assert!(!is_wireglyph_source("graph TD\n  A --> B"));
    assert_eq!(
        detect_diagram_type("swimlane-beta TB\nlane A"),
        DiagramType::Swimlane
    );
    assert_eq!(
        detect_diagram_type("sequenceDiagram"),
        DiagramType::Sequence
    );
    assert_eq!(detect_diagram_type("classDiagram"), DiagramType::Class);
    assert_eq!(detect_diagram_type("erDiagram"), DiagramType::Er);
    assert_eq!(
        detect_diagram_type("xychart-beta horizontal"),
        DiagramType::XyChart
    );
    assert_eq!(
        detect_diagram_type("stateDiagram-v2"),
        DiagramType::Flowchart
    );
    // The type is read from the first line, comments included: this one is a flowchart.
    assert_eq!(
        detect_diagram_type("%% c\nsequenceDiagram"),
        DiagramType::Flowchart
    );
}

#[test]
fn plain_errors_come_back_as_render_failures() {
    let got = codes_of(render_svg("graph\n  A --> B", &MermaidOptions::default()));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, "E_DSL_RENDER");
    assert!(got[0].1.starts_with("Invalid mermaid header: \"graph\"."));
    let got = codes_of(render_svg("%% only a comment", &MermaidOptions::default()));
    assert_eq!(got[0].1, "Empty mermaid diagram");
}

#[test]
fn empty_diagrams_fail_the_geometry_guard() {
    for (source, kind) in [
        ("sequenceDiagram", "sequence"),
        ("classDiagram", "class"),
        ("erDiagram", "er"),
    ] {
        let got = codes_of(render_svg(source, &MermaidOptions::default()));
        assert_eq!(got.len(), 2, "{source}");
        assert_eq!(
            got[0],
            (
                codes::BM_E_NONFINITE_GEOMETRY,
                format!("{kind}.width = 0 (must be > 0)")
            )
        );
        assert_eq!(
            got[1],
            (
                codes::BM_E_NONFINITE_GEOMETRY,
                format!("{kind}.height = 0 (must be > 0)")
            )
        );
    }
}

#[test]
fn entities_in_the_source_are_decoded() {
    let svg = render_svg(
        "graph TD\n  A[Tom &amp; Jerry] --> B[List&lt;T&gt;]",
        &MermaidOptions::default(),
    )
    .unwrap();
    assert!(svg.contains("data-label=\"Tom &amp; Jerry\""));
    assert!(svg.contains("data-label=\"List&lt;T&gt;\""));
}

#[test]
fn flowchart_parser_reads_chains_groups_and_styles() {
    let g = parse_mermaid("graph LR\n  A & B --> C -. note .-> D((d))\n  classDef x fill:#fff;\n  D:::x\n  linkStyle default stroke:red").unwrap();
    assert_eq!(g.edges.len(), 3, "A->C, B->C, C->D");
    assert_eq!(
        (
            g.edges[2].source.as_str(),
            g.edges[2].style,
            g.edges[2].label.as_deref()
        ),
        ("C", EdgeStyle::Dotted, Some("note"))
    );
    assert!(g.edges[2].has_arrow_end, "`.->` closes with an arrow");
    assert_eq!(g.nodes["D"].shape, NodeShape::Circle);
    assert_eq!(g.class_assignments["D"], "x");
    assert_eq!(g.class_defs["x"]["fill"], "#fff");
}

#[test]
fn state_parser_numbers_the_pseudostates() {
    let g = parse_mermaid("stateDiagram-v2\n  [*] --> A\n  A --> [*]\n  [*] --> B\n  B --> [*]")
        .unwrap();
    let ids: Vec<&str> = g.nodes.keys().map(String::as_str).collect();
    assert_eq!(ids, ["_start", "A", "_end", "_start2", "B", "_end2"]);
}

#[test]
fn swimlane_errors_carry_their_codes() {
    for (source, code) in [
        ("swimlane XX\nlane A\n  n", codes::SWL_E_DIRECTION),
        ("swimlane two words\nlane A", codes::SWL_E_HEADER),
        ("swimlane\nlane A\n  n\nlane A\n  m", codes::SWL_E_LANE),
        ("swimlane\nsubgraph A\n  n", codes::SWL_E_END),
        ("swimlane\nlane A\n  n --> m", codes::SWL_E_LANE),
        ("swimlane\nlane A\n  n\nstyle n bogus:1", codes::SWL_E_STYLE),
        ("swimlane\nlane A\n  !!!", codes::SWL_E_SYNTAX),
    ] {
        let got = codes_of(render_svg(source, &MermaidOptions::default()));
        assert_eq!(got[0].0, code, "{source:?}: {got:?}");
    }
}

#[test]
fn swimlane_lanes_by_subgraph_and_titles_render() {
    let svg = render_svg(
        "swimlane TB\naccTitle: Flow\naccDescr: A to B\nsubgraph L1 [First]\n  a(A)\nend\nsubgraph L2\n  b{B}\nend\na --> b",
        &MermaidOptions::default(),
    )
    .unwrap();
    assert!(svg.contains("<title>Flow</title>") && svg.contains("<desc>A to B</desc>"));
    assert!(svg.contains("data-lane-id=\"L1\"") && svg.contains("data-lane-id=\"L2\""));
}

#[test]
fn xychart_without_data_still_has_a_default_axis() {
    let svg = render_svg(
        "xychart-beta\n  title \"Empty\"",
        &MermaidOptions::default(),
    )
    .unwrap();
    assert!(svg.contains("Empty"));
}

#[test]
fn xychart_colours_are_resolved_for_every_series() {
    let svg = render_svg(
        "xychart-beta\n  bar [1,2]\n  bar [2,3]\n  line [3,4]\n  line [1,1]",
        &MermaidOptions::default(),
    )
    .unwrap();
    assert!(!svg.contains("var(") && !svg.contains("color-mix("));
    for idx in 0..4 {
        assert!(
            svg.contains(&format!(".xychart-bar.xychart-color-{idx} {{ stroke: #")),
            "series {idx}"
        );
    }
}
