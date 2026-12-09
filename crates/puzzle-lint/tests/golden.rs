//! Findings and fixes checked against textlint.
//!
//! `data/corpus/` has Markdown files written for this crate, with invented
//! content. The expected findings (`expected-N.json`) and fixed texts
//! (`fixed-N-*.md`) were produced by running textlint 15.7.1 with
//! textlint-rule-preset-ja-spacing 3.0.0 (rules at 3.1.0) and
//! textlint-rule-prh 6.1.0 in the three configurations below.
//! `stylish-1.txt` is textlint's stylish formatter output for the first one.
//! `section-refs.expected.json` comes from the TypeScript predecessor's
//! `validateSectionRefs`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::needless_pass_by_value,
    reason = "integration tests fail by panicking and pass fixtures by value"
)]

use std::path::{Path, PathBuf};

use puzzle_lint::{LintConfig, Preset, RuleSetting, lint, stylish};
use serde_json::{Value, json};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/corpus")
}

fn rules(value: Value) -> std::collections::BTreeMap<String, RuleSetting> {
    value
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            let setting = match v {
                Value::Object(o) => RuleSetting::Options(o.clone()),
                other => RuleSetting::Enabled(other.as_bool().unwrap()),
            };
            (k.clone(), setting)
        })
        .collect()
}

/// The three configurations of the golden files.
fn config(n: u32) -> LintConfig {
    let prh = vec![corpus().join("prh-corpus.yml")];
    match n {
        // The preset and the dictionary, defaults everywhere.
        1 => LintConfig {
            presets: vec![Preset::JaSpacing],
            prh,
            ..LintConfig::default()
        },
        // Every option that changes what is checked.
        2 => LintConfig {
            presets: vec![Preset::JaSpacing],
            rules: rules(json!({
                "ja-space-between-half-and-full-width": {"space": "always", "lintStyledNode": true},
                "ja-space-around-code": {"before": true, "after": true},
                "ja-space-around-link": {"before": true, "after": true},
                "ja-space-around-emphasis": {"before": true, "after": true},
                "ja-space-around-strong": {"before": true, "after": true, "cjkFriendlyEmphasis": true},
                "prh": {"checkLink": true, "checkBlockQuote": true, "checkEmphasis": true, "checkHeader": false}
            })),
            prh,
            ..LintConfig::default()
        },
        // `space` as a list, punctuation checked, allowed texts; no dictionary.
        3 => LintConfig {
            presets: vec![Preset::JaSpacing],
            rules: rules(json!({
                "ja-space-between-half-and-full-width": {
                    "space": ["alphabets"],
                    "exceptPunctuation": false,
                    "allows": ["/test/", "English"]
                }
            })),
            ..LintConfig::default()
        },
        _ => unreachable!(),
    }
}

const FILES: [&str; 2] = ["spacing.md", "prh.md"];

#[test]
fn findings_match_textlint() {
    for n in 1..=3 {
        let expected: Value = serde_json::from_str(
            &std::fs::read_to_string(corpus().join(format!("expected-{n}.json"))).unwrap(),
        )
        .unwrap();
        let files: Vec<PathBuf> = FILES.iter().map(|f| corpus().join(f)).collect();
        let report = lint(&files, &config(n), false);
        assert!(
            report.diagnostics.is_empty(),
            "config {n}: {:?}",
            report.diagnostics
        );
        for file in &report.files {
            let name = file.path.file_name().unwrap().to_str().unwrap();
            let mut got: Vec<(String, u32, u32, String)> = file
                .messages
                .iter()
                .filter(|m| m.rule != "validate-section-refs")
                .map(|m| (m.rule.clone(), m.line, m.column, m.message.clone()))
                .collect();
            let mut want: Vec<(String, u32, u32, String)> = expected[name]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    (
                        m["rule"].as_str().unwrap().to_string(),
                        m["line"].as_u64().unwrap() as u32,
                        m["column"].as_u64().unwrap() as u32,
                        m["message"].as_str().unwrap().to_string(),
                    )
                })
                .collect();
            got.sort();
            want.sort();
            assert_eq!(got, want, "config {n}, {name}");
        }
    }
}

#[test]
fn fixes_match_textlint() {
    for n in 1..=3 {
        let files: Vec<PathBuf> = FILES.iter().map(|f| corpus().join(f)).collect();
        let report = lint(&files, &config(n), true);
        assert!(
            report.diagnostics.is_empty(),
            "config {n}: {:?}",
            report.diagnostics
        );
        for file in &report.files {
            let name = file.path.file_name().unwrap().to_str().unwrap();
            let original = std::fs::read_to_string(&file.path).unwrap();
            let want = std::fs::read_to_string(corpus().join(format!("fixed-{n}-{name}"))).unwrap();
            assert_eq!(
                file.fixed.as_deref().unwrap_or(&original),
                want,
                "config {n}, {name}"
            );
        }
    }
}

#[test]
fn section_refs_match_the_predecessor() {
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(corpus().join("section-refs.expected.json")).unwrap(),
    )
    .unwrap();
    let report = lint(
        &[corpus().join("section-refs.md")],
        &LintConfig::default(),
        false,
    );
    let got: Vec<(u32, u32, String)> = report.files[0]
        .messages
        .iter()
        .map(|m| {
            assert_eq!(m.rule, "validate-section-refs");
            (m.line, m.column, m.message.clone())
        })
        .collect();
    let want: Vec<(u32, u32, String)> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["line"].as_u64().unwrap() as u32,
                m["column"].as_u64().unwrap() as u32,
                m["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(got, want);
}

/// The stylish text of configuration 1 equals textlint's formatter output,
/// apart from the hint on the last line.
#[test]
fn stylish_matches_textlints_formatter() {
    let files: Vec<PathBuf> = FILES.iter().map(|f| corpus().join(f)).collect();
    let report = lint(&files, &config(1), false);
    let got = stylish(&report, false).replace(&puzzle_diag::slash_path(&corpus()), "@DIR@");
    let want = std::fs::read_to_string(corpus().join("stylish-1.txt")).unwrap();
    assert_eq!(got, want);
}
