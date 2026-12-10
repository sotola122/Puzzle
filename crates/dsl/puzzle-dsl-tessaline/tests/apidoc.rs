//! Puzzle's `apidoc` entry: what it changes against the library, checked on
//! the library's own example specs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Options, Output, Request, Want};
use puzzle_dsl_tessaline::{references, render, stylesheet};

const FLEET: &str = include_str!("specs/garden-http.yml");
const BLE: &str = include_str!("specs/garden-ble.yml");

fn spec(text: &str) -> String {
    text.to_owned()
}

fn run(description: &str, id: &str, want: Want) -> Result<puzzle_dsl_core::Rendered, Diagnostics> {
    run_with(description, id, want, "")
}

fn run_with(
    description: &str,
    id: &str,
    want: Want,
    id_prefix: &str,
) -> Result<puzzle_dsl_core::Rendered, Diagnostics> {
    let files = vec![("specs/x.yml".to_owned(), spec(id))];
    let options = Options::default();
    render(&Request {
        source: description,
        files: &files,
        options: &options,
        id_prefix,
        want,
    })
}

fn html(rendered: puzzle_dsl_core::Rendered) -> String {
    match rendered.output {
        Output::Html(html) => html,
        Output::Svg(_) => panic!("expected HTML"),
    }
}

fn svg(rendered: puzzle_dsl_core::Rendered) -> puzzle_dsl_core::Svg {
    match rendered.output {
        Output::Svg(mut all) => {
            assert_eq!(all.len(), 1);
            all.remove(0)
        }
        Output::Html(_) => panic!("expected SVG"),
    }
}

fn first_code(diagnostics: &Diagnostics) -> &'static str {
    diagnostics.iter().next().expect("a diagnostic").code
}

#[test]
fn tables_are_drawn_in_the_order_given() {
    let operation = first_operation_id(&spec(FLEET));
    let description = format!(
        "source: specs/x.yml\noperation: {operation}\ninclude:\n  tables: [errors, address]\n"
    );
    let out = html(run(&description, FLEET, Want::Html).unwrap());
    let errors = out.find("if-error-table").expect("errors table");
    let address = out.find("if-address-table").expect("address table");
    assert!(errors < address, "errors come first");
    assert!(
        !out.contains("if-overview-table"),
        "the overview is only drawn when listed"
    );
    assert!(!out.contains("if-meta-table"));
    assert!(!out.contains("if-field-table"));

    let with_overview = format!(
        "source: specs/x.yml\noperation: {operation}\ninclude:\n  tables: [address, overview]\n"
    );
    let out = html(run(&with_overview, FLEET, Want::Html).unwrap());
    assert!(out.contains("if-overview-table"));
    assert!(out.find("if-overview-table").unwrap() < out.find("if-address-table").unwrap());
}

#[test]
fn a_selector_covers_a_family_or_one_member() {
    let operation = first_operation_with(&spec(FLEET), "parameters");
    let all = html(
        run(
            &format!(
                "source: specs/x.yml\noperation: {operation}\ninclude: {{tables: [parameters]}}"
            ),
            FLEET,
            Want::Html,
        )
        .unwrap(),
    );
    let tables = all.matches("if-field-table").count();
    assert!(tables >= 1);
    let none = html(
        run(
            &format!(
                "source: specs/x.yml\noperation: {operation}\ninclude: {{tables: ['parameters.no-such-group']}}"
            ),
            FLEET,
            Want::Html,
        )
        .unwrap(),
    );
    assert_eq!(none.matches("<table").count(), 0);
    assert!(
        none.contains("if-operation__title"),
        "the operation card stays"
    );
}

#[test]
fn ble_tables_have_their_own_ids() {
    let operation = first_operation_id(&spec(BLE));
    let out = html(
        run(
            &format!(
                "source: specs/x.yml\noperation: {operation}\ninclude: {{tables: [gatt-characteristics, gatt-service]}}"
            ),
            BLE,
            Want::Html,
        )
        .unwrap(),
    );
    assert!(
        out.find("if-table--gatt-characteristics").unwrap()
            < out.find("if-table--gatt-service").unwrap()
    );
    assert!(!out.contains("if-table--gatt-descriptors"));
}

#[test]
fn the_svg_is_as_wide_as_the_body_and_keeps_headings_out() {
    let operation = first_operation_id(&spec(FLEET));
    let figure = svg(run(
        &format!("source: specs/x.yml\noperation: {operation}\nrenderer: svg"),
        FLEET,
        Want::Html,
    )
    .unwrap());
    // 160 mm at 96 px per inch.
    assert!(
        (figure.width - 160.0 * 96.0 / 25.4).abs() < 0.01,
        "{}",
        figure.width
    );
    assert!(figure.height > 100.0);
    assert_eq!(figure.alt, "");
    assert!(figure.xml.starts_with("<svg "));
    // The spec's title is only the label of the figure, not text on it.
    assert!(
        !figure.xml.contains(">Garden Hub REST API"),
        "{}",
        &figure.xml[..400]
    );
    assert!(!figure.xml.contains("var(") && !figure.xml.contains("color-mix"));
    assert!(
        figure
            .xml
            .contains("font-family=\"'Inter','Noto Sans CJK JP',sans-serif\"")
    );
    // Palette colours replace the library's blue.
    assert!(figure.xml.contains("fill=\"#2b5797\""));
    assert!(!figure.xml.contains("#005ead"));
}

#[test]
fn want_decides_only_when_the_renderer_is_not_svg() {
    let operation = first_operation_id(&spec(FLEET));
    let base = format!("source: specs/x.yml\noperation: {operation}\n");
    assert!(matches!(
        run(&base, FLEET, Want::Html).unwrap().output,
        Output::Html(_)
    ));
    assert!(matches!(
        run(&base, FLEET, Want::Svg).unwrap().output,
        Output::Svg(_)
    ));
    let html_asked = format!("{base}renderer: html\n");
    assert!(matches!(
        run(&html_asked, FLEET, Want::Svg).unwrap().output,
        Output::Svg(_)
    ));
    assert!(matches!(
        run(&html_asked, FLEET, Want::Html).unwrap().output,
        Output::Html(_)
    ));
    let svg_asked = format!("{base}renderer: svg\n");
    assert!(matches!(
        run(&svg_asked, FLEET, Want::Html).unwrap().output,
        Output::Svg(_)
    ));
}

#[test]
fn id_prefix_reaches_the_anchors() {
    let out = html(run_with("source: specs/x.yml", FLEET, Want::Html, "fig2-").unwrap());
    assert!(out.contains("href=\"#fig2-if-op-"));
    assert!(out.contains("id=\"fig2-if-op-"));
}

#[test]
fn failures_are_diagnostics() {
    let cases = [
        ("source: specs/x.yml\nrenderer: pdf", "E_DSL_RENDER"),
        ("renderer: svg", "E_DSL_RENDER"),
        ("source: '  '", "E_DSL_RENDER"),
        ("- a", "E_DSL_RENDER"),
        ("source: specs/x.yml\ninclude: x", "E_DSL_RENDER"),
        ("source: specs/x.yml\ninclude: {tags: x}", "E_DSL_RENDER"),
        (
            "source: specs/x.yml\ninclude: {tables: [nope]}",
            "IF_E_UNKNOWN_TABLE",
        ),
        ("source: specs/missing.yml", "E_DSL_FILE_NOT_FOUND"),
        ("source: specs/x.yml\noperation: nope", "IF_E_EMPTY_FILTER"),
    ];
    for (description, code) in cases {
        let diagnostics = run(description, FLEET, Want::Html).unwrap_err();
        assert_eq!(first_code(&diagnostics), code, "{description}");
    }
    // Several operations cannot become one SVG.
    let diagnostics = run("source: specs/x.yml\nrenderer: svg", FLEET, Want::Html).unwrap_err();
    assert_eq!(first_code(&diagnostics), "IF_E_SVG_MULTI_OP");
}

#[test]
fn a_broken_spec_reports_every_error_with_its_path() {
    let files = vec![(
        "s.yml".to_owned(),
        "apiVersion: interface-spec/v2\ninfo: {id: a, title: '', version: '1'}\noperations:\n  - id: x\n".to_owned(),
    )];
    let options = Options::default();
    let diagnostics = render(&Request {
        source: "source: s.yml",
        files: &files,
        options: &options,
        id_prefix: "",
        want: Want::Html,
    })
    .unwrap_err();
    let hints: Vec<_> = diagnostics
        .iter()
        .filter_map(|d| d.hint.as_deref())
        .collect();
    assert_eq!(first_code(&diagnostics), "IF_E_VALIDATE");
    assert!(hints.contains(&"apiVersion"));
    assert!(hints.contains(&"info.title"));
    assert!(hints.contains(&"operations[0].title"));
}

#[test]
fn references_name_the_spec_file() {
    assert_eq!(references("source: specs/x.yml"), ["specs/x.yml"]);
    assert_eq!(references("{\"source\": \" a.yml \"}"), ["a.yml"]);
    for none in [
        "",
        "source: 3",
        "source: ''",
        "- a",
        "source: [",
        "renderer: svg",
    ] {
        assert!(references(none).is_empty(), "{none}");
    }
}

#[test]
fn the_stylesheet_follows_the_palette() {
    let css = stylesheet(
        &puzzle_dsl_core::Palette::blueprint(),
        &puzzle_dsl_core::Fonts::default(),
    );
    assert!(css.contains("--if-accent: #2b5797;"));
    assert!(css.contains(".if-operation"));
}

fn first_operation_id(spec: &str) -> String {
    spec.lines()
        .find_map(|line| line.strip_prefix("  - id: "))
        .expect("an operation")
        .trim()
        .to_owned()
}

/// The first operation whose block mentions `needle`.
fn first_operation_with(spec: &str, needle: &str) -> String {
    let mut current = None;
    for line in spec.lines() {
        if let Some(id) = line.strip_prefix("  - id: ") {
            current = Some(id.trim().to_owned());
        }
        if line.starts_with(&format!("    {needle}:")) {
            return current.expect("inside an operation");
        }
    }
    panic!("no operation with {needle}");
}
