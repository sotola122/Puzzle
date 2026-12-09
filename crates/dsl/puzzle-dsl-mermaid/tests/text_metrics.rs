//! Pinned values of the width estimator: a handful of ASCII, kana and kanji
//! strings, the character classes, the full code-point table and multi-line
//! metrics. The table was compared with the TypeScript original on 2026-12-06;
//! these values keep the same classes under regression.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_dsl_core::TextMeasurer;
use puzzle_dsl_mermaid::text::{
    Measurer, char_width, char_width_table, measure_multiline, measure_text_width,
    normalize_br_tags,
};

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn widths_pin_ascii_kana_and_kanji() {
    // "Hello": 1.2 + 1.0 + 0.4 + 0.4 + 1.0 = 4.0 char widths at weight 500.
    close(measure_text_width("Hello", 10.0, 500.0), 24.3);
    // Full-width kana and kanji are 2.0 each; 4.0 * 10 * 0.54 + 1.5.
    close(measure_text_width("かな", 10.0, 400.0), 23.1);
    close(measure_text_width("漢字", 10.0, 400.0), 23.1);
    // Wide letters at weight 500: 3.0 * 13 * 0.57 + 13 * 0.15.
    close(measure_text_width("MM", 13.0, 500.0), 24.18);
    // Weight 600+ uses 0.60: (1.2 + 0.4) * 10 * 0.60 + 1.5.
    close(measure_text_width("A1", 10.0, 600.0), 11.1);
    assert_eq!(
        Measurer.width("かな", 10.0, 400),
        measure_text_width("かな", 10.0, 400.0)
    );
}

#[test]
fn character_classes_stay_put() {
    assert_eq!(char_width('W'), 1.5);
    assert_eq!(char_width('i'), 0.4);
    assert_eq!(char_width(' '), 0.3);
    assert_eq!(char_width('か'), 2.0);
    assert_eq!(char_width('漢'), 2.0);
    assert_eq!(char_width('\u{0301}'), 0.0, "combining marks add no width");
    let table = char_width_table();
    assert_eq!(table.get('M'), Some(1.5));
    assert_eq!(table.get('か'), Some(2.0));
    assert_eq!(table.get('\u{10FFFF}'), Some(2.0));
}

#[test]
fn multiline_metrics_pin_the_line_geometry() {
    let m = measure_multiline("a\nbb", 10.0, 400.0);
    close(m.width, 12.3);
    close(m.height, 26.0);
    close(m.line_height, 13.0);
    assert_eq!(m.lines, ["a", "bb"]);
}

#[test]
fn labels_normalise_like_the_original() {
    assert_eq!(normalize_br_tags("a<br/>b<BR>c\\nd"), "a\nb\nc\nd");
    assert_eq!(normalize_br_tags("\"quoted\""), "quoted");
    assert_eq!(normalize_br_tags("\""), "");
    assert_eq!(
        normalize_br_tags("**bold** and *it* and ~~gone~~"),
        "<b>bold</b> and <i>it</i> and <s>gone</s>"
    );
    assert_eq!(normalize_br_tags("2 * 3 * 4"), "2 * 3 * 4");
    assert_eq!(normalize_br_tags("a<sub>x</sub>"), "ax");
    assert_eq!(normalize_br_tags("*a**b*"), "*a**b*");
}
