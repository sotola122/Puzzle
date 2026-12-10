//! Snapshots over the committed example specs in `tests/specs` (fictional
//! garden devices). They need no golden files: HTML and SVG, in the library's
//! own form and in Puzzle's (`render`), with and without `include.tables`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::format_push_string,
    clippy::format_collect,
    reason = "integration tests fail by panicking and build expected text with format!"
)]

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Options, Output, Request, Want};
use puzzle_dsl_tessaline::{
    Filter, RenderOptions, filter_operations, normalize_spec, parse_interface_spec,
    render_interface_html, render_interface_svg,
};

const HTTP: &str = include_str!("specs/garden-http.yml");
const BLE: &str = include_str!("specs/garden-ble.yml");
const MQTT: &str = include_str!("specs/garden-mqtt.yml");
const JA: &str = include_str!("specs/garden-ja.yml");

const SPECS: [(&str, &str, &str); 4] = [
    ("http", HTTP, "sensors.list"),
    ("ble", BLE, "probe.environment"),
    ("mqtt", MQTT, "telemetry.publish"),
    ("ja", JA, "waterings.start"),
];

fn puzzle(spec: &str, description: &str, want: Want) -> Result<Output, Diagnostics> {
    let files = vec![("spec.yml".to_owned(), spec.to_owned())];
    let options = Options::default();
    puzzle_dsl_tessaline::render(&Request {
        source: description,
        files: &files,
        options: &options,
        id_prefix: "",
        want,
    })
    .map(|rendered| rendered.output)
}

fn html(spec: &str, description: &str) -> String {
    match puzzle(spec, description, Want::Html).unwrap() {
        Output::Html(html) => html,
        Output::Svg(_) => panic!("expected HTML"),
    }
}

fn svg(spec: &str, description: &str) -> String {
    match puzzle(spec, description, Want::Svg).unwrap() {
        Output::Svg(all) => {
            assert_eq!(all.len(), 1);
            format!("{}x{}\n{}\n", all[0].width, all[0].height, all[0].xml)
        }
        Output::Html(_) => panic!("expected SVG"),
    }
}

#[test]
fn library_html() {
    for (name, spec, _) in SPECS {
        let result = render_interface_html(spec, &RenderOptions::default()).unwrap();
        insta::assert_snapshot!(format!("library_html_{name}"), result.html);
    }
}

#[test]
fn library_svg() {
    for (name, spec, operation) in SPECS {
        let options = RenderOptions {
            operation: Some(operation.to_owned()),
            ..RenderOptions::default()
        };
        let result = render_interface_svg(spec, &options).unwrap();
        insta::assert_snapshot!(format!("library_svg_{name}"), result.svg);
    }
}

#[test]
fn normalized_specs() {
    for (name, spec, _) in SPECS {
        let parsed = parse_interface_spec(spec, None).unwrap();
        let operations = filter_operations(&parsed.spec, &Filter::default());
        let normalized = normalize_spec(&parsed.spec, &operations);
        insta::assert_snapshot!(
            format!("normalized_{name}"),
            serde_json::to_string_pretty(&normalized).unwrap()
        );
    }
}

#[test]
fn puzzle_html_with_every_table() {
    for (name, spec, _) in SPECS {
        insta::assert_snapshot!(
            format!("puzzle_html_{name}"),
            html(spec, "source: spec.yml")
        );
    }
}

#[test]
fn puzzle_html_with_selected_tables() {
    let selected = html(
        HTTP,
        "source: spec.yml\noperation: sensors.list\ninclude:\n  tables: [errors, address, parameters.query, examples]\n",
    );
    insta::assert_snapshot!("puzzle_html_http_selected", selected);

    let ble = html(
        BLE,
        "source: spec.yml\ninclude:\n  tables: [gatt-characteristics, characteristic-value, gatt-service]\n",
    );
    insta::assert_snapshot!("puzzle_html_ble_selected", ble);

    let messages = html(
        MQTT,
        "source: spec.yml\ninclude:\n  tables: [messages.2, request, messages.1, overview]\n",
    );
    insta::assert_snapshot!("puzzle_html_mqtt_selected", messages);

    let filtered = html(
        HTTP,
        "source: spec.yml\ninclude:\n  tags: [sensor]\n  tables: [overview, responses]\n",
    );
    insta::assert_snapshot!("puzzle_html_http_filtered", filtered);
}

#[test]
fn puzzle_svg_with_every_table() {
    for (name, spec, operation) in SPECS {
        insta::assert_snapshot!(
            format!("puzzle_svg_{name}"),
            svg(
                spec,
                &format!("source: spec.yml\noperation: {operation}\nrenderer: svg")
            )
        );
    }
}

#[test]
fn puzzle_svg_with_selected_tables() {
    insta::assert_snapshot!(
        "puzzle_svg_http_selected",
        svg(
            HTTP,
            "source: spec.yml\noperation: readings.create\ninclude:\n  tables: [request, response, retry, address]\n"
        )
    );
    insta::assert_snapshot!(
        "puzzle_svg_ja_selected",
        svg(
            JA,
            "source: spec.yml\ninclude:\n  tables: [parameters, errors]\n"
        )
    );
}

fn report(diagnostics: &Diagnostics) -> String {
    diagnostics
        .iter()
        .map(|d| {
            let at = d
                .span
                .as_ref()
                .map_or_default(|s| format!(" @{}:{}", s.line, s.column));
            format!(
                "{} {:?} {}{} [{}]",
                d.code,
                d.severity,
                d.message,
                at,
                d.hint.as_deref().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn diagnostics_of_broken_specs() {
    let broken = HTTP
        .replace("version: 1.2.0", "version: ''")
        .replace("schema: Reading", "schema: Missing");
    let from =
        |description: &str, spec: &str| report(&puzzle(spec, description, Want::Html).unwrap_err());
    let mut out = String::new();
    for (title, description, spec) in [
        ("validation", "source: spec.yml", broken.as_str()),
        ("syntax", "source: spec.yml", "a: [1, 2\nb: 3"),
        (
            "table id",
            "source: spec.yml\ninclude: {tables: [adress]}",
            HTTP,
        ),
        ("empty filter", "source: spec.yml\noperation: none", HTTP),
        (
            "several operations",
            "source: spec.yml\nrenderer: svg",
            HTTP,
        ),
        ("missing file", "source: other.yml", HTTP),
        ("renderer", "source: spec.yml\nrenderer: png", HTTP),
        ("fence syntax", "source: [", HTTP),
    ] {
        out.push_str(&format!("## {title}\n{}\n\n", from(description, spec)));
    }
    insta::assert_snapshot!("diagnostics", out);
}

#[test]
fn warnings_travel_with_the_output() {
    let ble = BLE.replace("uuid: \"0x2902\"", "uuid: \"0x2903\"");
    let files = vec![("spec.yml".to_owned(), ble)];
    let options = Options::default();
    let rendered = puzzle_dsl_tessaline::render(&Request {
        source: "source: spec.yml",
        files: &files,
        options: &options,
        id_prefix: "",
        want: Want::Html,
    })
    .unwrap();
    insta::assert_snapshot!("warnings", report(&rendered.warnings));
}

#[test]
fn the_stylesheet_for_the_bundled_palette() {
    let css = puzzle_dsl_tessaline::stylesheet(
        &puzzle_dsl_core::Palette::blueprint(),
        &puzzle_dsl_core::Fonts::default(),
    );
    let root: String = css
        .lines()
        .take_while(|line| !line.starts_with('}'))
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("stylesheet_root", root);
}
