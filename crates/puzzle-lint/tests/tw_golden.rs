//! Findings and fixes of the `ja-technical-writing` rules checked against
//! textlint.
//!
//! `data/corpus-tw/` has two Markdown files written for this crate, with
//! invented content. `expected-*.json` and `fixed-*` were produced by running
//! textlint 15.7.1 with textlint-rule-preset-ja-technical-writing 12.0.2 in the
//! three configurations below.
//!
//! The configurations that read morphemes need a vibrato-compiled IPADIC: set
//! the environment variable `PUZZLE_TEST_DICT` to its path (`system.dic` or
//! `system.dic.zst`). Without it those two tests are skipped, not failed.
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

use puzzle_lint::{LintConfig, Preset, RuleSetting, lint};
use serde_json::{Value, json};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/corpus-tw")
}

const FILES: [&str; 2] = ["stage2.md", "stage3.md"];

/// Rules that read morphemes.
const NEEDS_DICTIONARY: [&str; 11] = [
    "max-ten",
    "no-mix-dearu-desumasu",
    "no-double-negative-ja",
    "no-dropping-the-ra",
    "no-doubled-conjunctive-particle-ga",
    "no-doubled-conjunction",
    "no-doubled-joshi",
    "ja-no-weak-phrase",
    "ja-no-successive-word",
    "ja-no-abusage",
    "ja-no-redundant-expression",
];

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

fn config(name: &str, dictionary: Option<PathBuf>) -> LintConfig {
    let rules = match name {
        // The preset, every option at the preset's default.
        "default" => json!({}),
        // Every option that changes what is checked.
        "options" => json!({
            "no-doubled-joshi": {"min_interval": 2, "strict": true, "allow": ["は"]},
            "no-mix-dearu-desumasu": {
                "strict": true, "preferInBody": "である", "preferInHeader": "ですます", "preferInList": ""
            },
            "ja-no-successive-word": {"allowSymbol": true, "allowOnomatopee": false, "allow": ["/です/"]},
            "max-ten": {"max": 1, "strict": true},
            "sentence-length": {"max": 30, "skipPatterns": ["/[ぁ-ん]+/"]},
            "max-kanji-continuous-len": {"max": 2, "allow": ["高速道路"]},
            "ja-no-mixed-period": {
                "periodMark": "．", "allowPeriodMarks": ["。"], "allowEmojiAtEnd": true,
                "forceAppendPeriod": true
            },
            "no-exclamation-question-mark": {
                "allowFullWidthExclamation": true, "allow": ["/Yahoo[!？]/"]
            },
            "max-comma": {"max": 1},
            "ja-unnatural-alphabet": {"allow": ["a"], "allowCommonCase": false},
            "no-invalid-control-character": {"allow": ["\u{1}"]},
            "ja-no-redundant-expression": {"dictOptions": {"dict1": {"disabled": true}}}
        }),
        // The rules that need no dictionary.
        "nodict" => {
            let off: serde_json::Map<String, Value> = NEEDS_DICTIONARY
                .iter()
                .map(|r| (r.to_string(), json!(false)))
                .collect();
            Value::Object(off)
        }
        _ => unreachable!(),
    };
    LintConfig {
        presets: vec![Preset::JaTechnicalWriting],
        rules: self::rules(rules),
        dictionary,
        ..LintConfig::default()
    }
}

fn dictionary() -> Option<PathBuf> {
    std::env::var_os("PUZZLE_TEST_DICT").map(PathBuf::from)
}

fn check_findings(name: &str, dictionary: Option<PathBuf>) {
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(corpus().join(format!("expected-{name}.json"))).unwrap(),
    )
    .unwrap();
    let files: Vec<PathBuf> = FILES.iter().map(|f| corpus().join(f)).collect();
    let report = lint(&files, &config(name, dictionary), false);
    assert!(
        report.diagnostics.is_empty(),
        "{name}: {:?}",
        report.diagnostics
    );
    for file in &report.files {
        let file_name = file.path.file_name().unwrap().to_str().unwrap();
        let mut got: Vec<(String, u32, u32, String)> = file
            .messages
            .iter()
            .filter(|m| m.rule != "validate-section-refs")
            .map(|m| (m.rule.clone(), m.line, m.column, m.message.clone()))
            .collect();
        let mut want: Vec<(String, u32, u32, String)> = expected[file_name]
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
        assert_eq!(got, want, "{name}, {file_name}");
    }
}

fn check_fixes(name: &str, dictionary: Option<PathBuf>) {
    let files: Vec<PathBuf> = FILES.iter().map(|f| corpus().join(f)).collect();
    let report = lint(&files, &config(name, dictionary), true);
    assert!(
        report.diagnostics.is_empty(),
        "{name}: {:?}",
        report.diagnostics
    );
    for file in &report.files {
        let file_name = file.path.file_name().unwrap().to_str().unwrap();
        let original = std::fs::read_to_string(&file.path).unwrap();
        let want =
            std::fs::read_to_string(corpus().join(format!("fixed-{name}-{file_name}"))).unwrap();
        assert_eq!(
            file.fixed.as_deref().unwrap_or(&original),
            want,
            "{name}, {file_name}"
        );
    }
}

#[test]
fn rules_without_a_dictionary_match_textlint() {
    check_findings("nodict", None);
    check_fixes("nodict", None);
}

#[test]
fn all_rules_match_textlint() {
    let Some(dictionary) = dictionary() else {
        eprintln!("skipped: set PUZZLE_TEST_DICT to a vibrato-compiled IPADIC");
        return;
    };
    for name in ["default", "options"] {
        check_findings(name, Some(dictionary.clone()));
        check_fixes(name, Some(dictionary.clone()));
    }
}
