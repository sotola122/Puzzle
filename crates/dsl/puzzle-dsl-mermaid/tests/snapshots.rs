//! Snapshot tests over public example inputs (`tests/inputs/`): one per diagram type, rendered
//! the way Puzzle renders (palette of the bundled theme, transparent, resolved colours). They
//! keep the renderer honest without the golden files. Review changes with `cargo insta review`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_dsl_core::{Options, Output, Palette, Request, Want};
use puzzle_dsl_mermaid::render;

fn render_input(name: &str) -> String {
    let source = std::fs::read_to_string(format!(
        "{}/tests/inputs/{name}.mmd",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("input");
    let options = Options {
        palette: Palette::blueprint(),
        ..Options::default()
    };
    let request = Request {
        source: &source,
        files: &[],
        options: &options,
        id_prefix: "",
        want: Want::Svg,
    };
    let rendered = render(&request).unwrap_or_else(|d| {
        panic!(
            "{name}: {:?}",
            d.iter().map(|x| (x.code, &x.message)).collect::<Vec<_>>()
        )
    });
    let Output::Svg(svgs) = rendered.output else {
        panic!("{name}: not an SVG");
    };
    assert_eq!(svgs.len(), 1);
    svgs.into_iter().next().expect("one svg").xml
}

macro_rules! snapshot {
    ($($test:ident => $name:literal),* $(,)?) => {$(
        #[test]
        fn $test() {
            let svg = render_input($name);
            assert!(!svg.contains("var(") && !svg.contains("color-mix("), "unresolved CSS in {}", $name);
            insta::assert_snapshot!($name, svg);
        }
    )*};
}

snapshot! {
    flowchart_topology => "flowchart-ble-connection-topology",
    flowchart_pipeline => "flowchart-ci-release-pipeline",
    flowchart_shapes_and_styles => "own-flowchart-shapes",
    state_power_modes => "state-power-modes",
    state_composite => "own-state-composite",
    sequence_mqtt => "sequence-mqtt-command-ack",
    sequence_blocks_and_notes => "own-sequence-blocks",
    class_firmware_hal => "class-firmware-hal",
    er_device_fleet => "er-device-fleet",
    swimlane_basic => "swimlane-basic",
    swimlane_ble => "swimlane-ble-connect-notify",
    xychart_line => "xychart-heap-watermark",
    xychart_line_with_axis => "xychart-rssi-over-time",
    xychart_horizontal_combined => "own-xychart-combined",
}
