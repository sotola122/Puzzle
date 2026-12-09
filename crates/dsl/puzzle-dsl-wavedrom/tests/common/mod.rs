//! Helpers shared by the integration tests.
#![allow(dead_code)]

use puzzle_dsl_core::{Fonts, Output, Palette, Svg};
use puzzle_dsl_wavedrom::{Settings, render_json5};

pub const FIXTURES: &[&str] = &[
    "waves",
    "data-labels",
    "groups",
    "edges",
    "head-foot",
    "hscale",
    "japanese",
    "phase-period",
    "repeats",
];

pub fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.json5", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The settings `puzzle-dsl` builds for a document with the blueprint palette.
pub fn document() -> Settings {
    Settings::for_document(&Palette::blueprint(), &Fonts::default(), "")
}

pub fn render(source: &str, settings: &Settings) -> Svg {
    let rendered = render_json5(source, settings)
        .unwrap_or_else(|diagnostics| panic!("{:?}", diagnostics.iter().collect::<Vec<_>>()));
    let Output::Svg(mut svgs) = rendered.output else {
        panic!("WaveDrom renders SVG")
    };
    assert_eq!(svgs.len(), 1);
    svgs.remove(0)
}

pub fn render_fixture(name: &str) -> Svg {
    render(&fixture(name), &document())
}

/// The text of every `<tspan>` in document order (signal names, data, labels, header, footer).
pub fn texts(xml: &str) -> Vec<String> {
    xml.split("<tspan>")
        .skip(1)
        .map(|rest| rest.split("</tspan>").next().unwrap().to_owned())
        .collect()
}

/// The values of the attribute `name` in document order.
pub fn attributes<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let needle = format!(" {name}=\"");
    xml.split(&needle)
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}
