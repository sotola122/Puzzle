//! Diagnostics: codes, messages, positions and severities.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

mod common;

use common::document;
use puzzle_diag::Severity;
use puzzle_dsl_core::{is_relative, severity_of};
use puzzle_dsl_wavedrom::{codes, render_json5};

fn errors(source: &str) -> Vec<(&'static str, String)> {
    let diagnostics = render_json5(source, &document()).expect_err("an error is expected");
    assert!(diagnostics.iter().all(|d| d.severity == Severity::Error));
    diagnostics
        .iter()
        .map(|d| (d.code, d.message.clone()))
        .collect()
}

fn warnings(source: &str) -> Vec<(&'static str, String)> {
    let rendered = render_json5(source, &document()).expect("renders");
    assert!(
        rendered
            .warnings
            .iter()
            .all(|d| d.severity == Severity::Warning)
    );
    rendered
        .warnings
        .iter()
        .map(|d| (d.code, d.message.clone()))
        .collect()
}

#[test]
fn syntax_errors_carry_a_relative_line_and_column() {
    let diagnostics =
        render_json5("{\n  signal: [\n    { name: }\n  ]\n}", &document()).unwrap_err();
    let [diagnostic] = diagnostics.iter().collect::<Vec<_>>()[..] else {
        panic!("one diagnostic")
    };
    assert_eq!(diagnostic.code, codes::WD_E_PARSE);
    let span = diagnostic.span.as_ref().expect("a position");
    assert!(is_relative(span));
    assert_eq!((span.line, span.column), (3, 13));
}

#[test]
fn json5_is_accepted() {
    let source = "// comment\n{ signal: [ { name: 'a', wave: '01', }, ], /* more */ }";
    assert!(render_json5(source, &document()).is_ok());
}

#[test]
fn something_that_is_not_a_signal_diagram_is_a_parse_error() {
    for source in [
        "{}",
        "[]",
        "1",
        "\"x\"",
        "{signal: 3}",
        r"{reg: [{bits: 8}]}",
        r#"{signal: [{wave: "=", data: 5}]}"#,
    ] {
        let found = errors(source);
        assert_eq!(found.len(), 1, "{source}");
        assert_eq!(found[0].0, codes::WD_E_PARSE, "{source}");
    }
}

#[test]
fn a_diagram_needs_a_signal() {
    for source in [
        "{signal: []}",
        "{signal: [[]]}",
        r#"{signal: [["only a label"]]}"#,
    ] {
        assert_eq!(errors(source)[0].0, codes::WD_E_EMPTY, "{source}");
    }
    // A blank lane is a lane.
    assert!(render_json5("{signal: [{}]}", &document()).is_ok());
}

#[test]
fn values_out_of_range_are_rejected_together() {
    let source = r#"{signal: [{name: "a", wave: "01", period: 1e9, phase: 1e9}],
        head: {tick: 70000}, foot: {tock: 1, every: 70000}, config: {hscale: 101}}"#;
    let found = errors(source);
    assert!(
        found.iter().all(|(code, _)| *code == codes::WD_E_VALUE),
        "{found:?}"
    );
    let messages: Vec<&str> = found.iter().map(|(_, message)| message.as_str()).collect();
    for part in [
        "config.hscale",
        "head.tick",
        "foot.every",
        "period of signal \"a\" (lane 1)",
        "phase of signal \"a\" (lane 1)",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(part)),
            "{part} in {messages:?}"
        );
    }
}

#[test]
fn not_a_number_is_out_of_range() {
    assert_eq!(
        errors(r#"{signal: [{wave: "01", period: NaN}]}"#)[0].0,
        codes::WD_E_VALUE
    );
    assert_eq!(
        errors(r#"{signal: [{wave: "01", phase: Infinity}]}"#)[0].0,
        codes::WD_E_VALUE
    );
}

#[test]
fn a_diagram_wider_than_4096_cycles_is_rejected() {
    let wave = "01".repeat(2049);
    assert_eq!(
        errors(&format!(r#"{{signal: [{{wave: "{wave}"}}]}}"#))[0].0,
        codes::WD_E_LIMIT
    );
    let wave = "01".repeat(2048);
    assert!(render_json5(&format!(r#"{{signal: [{{wave: "{wave}"}}]}}"#), &document()).is_ok());
    // hscale counts, and so does period.
    assert_eq!(
        errors(r#"{signal: [{wave: "0101010101010101010101010101010101010101010101"}], config: {hscale: 100}}"#)[0].0,
        codes::WD_E_LIMIT
    );
    assert_eq!(
        errors(r#"{signal: [{wave: "p", period: 1024}, {wave: "ppppp", period: 1024}]}"#)[0].0,
        codes::WD_E_LIMIT
    );
}

#[test]
fn an_unknown_skin_is_a_warning() {
    let found = warnings(r#"{signal: [{wave: "01"}], config: {skin: "narrow"}}"#);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, codes::WD_W_SKIN_IGNORED);
    assert_eq!(
        warnings(r#"{signal: [{wave: "01"}], config: {skin: "default"}}"#),
        [] as [(&str, std::string::String); 0]
    );
}

#[test]
fn edges_that_cannot_be_drawn_are_warnings() {
    let source = r#"{signal: [{wave: "01", node: ".a"}, {wave: "01", node: ".b"}],
        edge: ["a->b ok", "a->", "", "zz->yy", "a->q", "p-b"]}"#;
    let found = warnings(source);
    assert!(
        found
            .iter()
            .all(|(code, _)| *code == codes::WD_W_EDGE_IGNORED),
        "{found:?}"
    );
    let messages: Vec<String> = found.into_iter().map(|(_, message)| message).collect();
    assert_eq!(messages.len(), 5, "{messages:?}");
    assert!(
        messages
            .iter()
            .any(|message| message.contains("a->q") && message.contains("`q`"))
    );
    assert!(!messages.iter().any(|message| message.contains("a->b ok")));
}

#[test]
fn the_codes_have_the_right_severity() {
    assert_eq!(severity_of(codes::WD_E_PARSE), Severity::Error);
    assert_eq!(severity_of(codes::WD_E_EMPTY), Severity::Error);
    assert_eq!(severity_of(codes::WD_E_VALUE), Severity::Error);
    assert_eq!(severity_of(codes::WD_E_LIMIT), Severity::Error);
    assert_eq!(severity_of(codes::WD_E_OUTPUT), Severity::Error);
    assert_eq!(severity_of(codes::WD_W_SKIN_IGNORED), Severity::Warning);
    assert_eq!(severity_of(codes::WD_W_EDGE_IGNORED), Severity::Warning);
}

#[test]
fn awkward_input_never_panics() {
    for source in [
        r#"{signal: [{wave: "01", period: 0}]}"#,
        r#"{signal: [{wave: "01", period: -1}]}"#,
        r#"{signal: [{wave: "01", phase: -3}]}"#,
        r#"{signal: [{wave: "|"}]}"#,
        r#"{signal: [{wave: "."}]}"#,
        r#"{signal: [{wave: "|.|"}]}"#,
        r#"{signal: [{wave: "あいう漢"}]}"#,
        r#"{signal: [{wave: "01", node: "あい"}], edge: ["あ->い", "い->あ x"]}"#,
        r#"{signal: [{wave: "01", data: []}], head: {tick: 0, every: 0}}"#,
        r#"{signal: [{wave: "01"}], head: {tick: 0, every: 65535}, foot: {tock: 65535}}"#,
        r#"{signal: [{wave: "=.|="}]}"#,
        r#"{signal: [{wave: "u.d.h.l.H.L."}, {wave: "2.3.4.5."}, {wave: "z.x."}]}"#,
        r#"{signal: [{wave: "pPnN"}, {wave: "PPPP"}], config: {hscale: 3}}"#,
        r#"{signal: [["g", ["h", {wave: "0"}]]]}"#,
    ] {
        let _ = render_json5(source, &document());
    }
}

#[test]
fn the_documented_unsupported_features_fail_or_are_ignored_as_documented() {
    // Markup in head.text is not a string.
    assert_eq!(
        errors(r#"{signal: [{wave: "01"}], head: {text: ["tspan", "x"]}}"#)[0].0,
        codes::WD_E_PARSE
    );
    // Register and logic diagrams have no `signal`.
    assert_eq!(
        errors(r#"{assign: [["out", ["~", "a"]]]}"#)[0].0,
        codes::WD_E_PARSE
    );
    // hbounds is ignored without a word.
    assert_eq!(
        warnings(r#"{signal: [{wave: "01"}], config: {hbounds: [0, 2]}}"#),
        [] as [(&str, std::string::String); 0]
    );
    // A period below one is one, a negative phase is no phase.
    let source = |lane: &str| format!(r#"{{signal: [{{wave: "p..", {lane}}}]}}"#);
    let reference = render_json5(&source("period: 1"), &document())
        .unwrap()
        .output;
    for lane in ["period: 0.5", "period: 0", "period: -1"] {
        assert_eq!(
            render_json5(&source(lane), &document()).unwrap().output,
            reference,
            "{lane}"
        );
    }
    let still = render_json5(&source("phase: 0"), &document())
        .unwrap()
        .output;
    assert_eq!(
        render_json5(&source("phase: -0.5"), &document())
            .unwrap()
            .output,
        still
    );
}
