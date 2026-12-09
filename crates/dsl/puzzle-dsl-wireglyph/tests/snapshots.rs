//! Snapshot tests over example inputs.
//!
//! The inputs in `tests/inputs/` are public protocol examples (IPv4, TCP, CAN FD, 802.11, USB,
//! BLE ATT), register and memory map examples, and fixtures written for Puzzle (the `dipsw-*`
//! ones and the made-up buoy, robot, irrigation and bicycle packets). Each is rendered the way
//! `puzzle-dsl` renders a fence (default palette, fonts and 160 mm by 239 mm body) and the whole
//! result is snapshotted: the SVG of every page, the figure caption (`Svg.alt`), the warnings, or
//! the diagnostics of a failure. A change that alters any drawn number shows up in
//! `tests/snapshots/`; review it with `cargo insta review`.
//!
//! Regenerate after an intended change: `INSTA_UPDATE=always cargo test -p puzzle-dsl-wireglyph --test snapshots`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use puzzle_diag::{Diagnostic, Severity};
use puzzle_dsl_core::{Options, Output, Request, Want};
use puzzle_dsl_wireglyph::{render_dipsw, render_memory_map, render_packet, render_register_map};

fn describe(d: &Diagnostic) -> String {
    let severity = match d.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let at = d
        .span
        .as_ref()
        .map_or(String::new(), |s| format!(" line {}", s.line));
    let hint = d.hint.as_ref().map_or(String::new(), |h| format!(" | {h}"));
    format!("[{}] {severity}{at}: {}{hint}", d.code, d.message)
}

fn render(path: &Path, options: &Options) -> String {
    let source = fs::read_to_string(path).unwrap();
    let request = Request {
        source: &source,
        files: &[],
        options,
        id_prefix: "",
        want: Want::Svg,
    };
    let result = match path.extension().and_then(|e| e.to_str()) {
        Some("packet") => render_packet(&request),
        Some("register") => render_register_map(&request),
        Some("memorymap") => render_memory_map(&request),
        Some("dipsw") => render_dipsw(&request),
        other => panic!("unknown input type {other:?}"),
    };
    let mut text = String::new();
    match result {
        Err(diagnostics) => {
            text.push_str("failed\n");
            for d in &diagnostics {
                writeln!(text, "{}", describe(d)).unwrap();
            }
        }
        Ok(rendered) => {
            let Output::Svg(svgs) = rendered.output else {
                panic!("HTML output");
            };
            writeln!(text, "alt: {}", svgs[0].alt).unwrap();
            writeln!(text, "pages: {}", svgs.len()).unwrap();
            for d in &rendered.warnings {
                writeln!(text, "{}", describe(d)).unwrap();
            }
            for (i, svg) in svgs.iter().enumerate() {
                writeln!(
                    text,
                    "--- page {} ({} x {} px)",
                    i + 1,
                    svg.width,
                    svg.height
                )
                .unwrap();
                text.push_str(&svg.xml);
            }
        }
    }
    text
}

#[test]
fn every_input_renders_to_its_snapshot() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/inputs");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    assert!(paths.len() >= 40, "{}", paths.len());
    let options = Options::default();
    for path in paths {
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .replace('.', "-");
        insta::with_settings!({ snapshot_path => "snapshots", prepend_module_to_snapshot => false }, {
            insta::assert_snapshot!(name, render(&path, &options));
        });
    }
}

#[test]
fn a_changed_page_size_changes_the_snapshot_text_but_not_the_diagnostics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/inputs");
    let mut narrow = Options::default();
    narrow.packet.body_width_mm = 120.0;
    narrow.packet.body_height_mm = 180.0;
    let ok = dir.join("packet-tcp-header.packet");
    assert_ne!(render(&ok, &narrow), render(&ok, &Options::default()));
    let bad = dir.join("packet-buoy-error-range-gap.packet");
    assert_eq!(render(&bad, &narrow), render(&bad, &Options::default()));
}
