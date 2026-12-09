//! The prh rule's own test suite.
//!
//! `data/prh-cases.json` holds the `valid` and `invalid` cases of
//! <https://github.com/textlint-rule/textlint-rule-prh> (test/prh-rule-tester-test.js,
//! MIT licence, version 6.1.0), written out as data. The three cases that
//! check comments in code blocks are left out: Puzzle does not parse code.
//! `data/prh/` holds the dictionaries from the same repository's
//! test/fixtures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::path::Path;

use puzzle_lint::{LintConfig, RuleSetting, lint_text};
use serde_json::Value;

mod common;
use common::position;

/// Replaces the `@FIX@/fixtures` placeholder in every string of the options.
/// The directory is spliced into the values, not into JSON text, so that the
/// backslashes of a Windows path need no escaping.
fn with_fixtures(value: &Value, dir: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("@FIX@/fixtures", dir)),
        Value::Array(items) => Value::Array(items.iter().map(|v| with_fixtures(v, dir)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), with_fixtures(v, dir)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn config(options: &Value) -> LintConfig {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/prh");
    let options = with_fixtures(options, dir.to_str().unwrap());
    LintConfig {
        rules: [(
            "prh".to_string(),
            RuleSetting::Options(options.as_object().unwrap().clone()),
        )]
        .into(),
        ..LintConfig::default()
    }
}

fn skipped(case: &Value) -> bool {
    case["options"]["checkCodeComment"]
        .as_array()
        .is_some_and(|languages| !languages.is_empty())
}

#[test]
fn upstream_cases() {
    let data: Value = serde_json::from_str(include_str!("data/prh-cases.json")).unwrap();
    let mut checked = 0;
    for case in data["valid"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| !skipped(c))
    {
        let text = case["text"].as_str().unwrap();
        let report = lint_text(text, &config(&case["options"]), false).unwrap();
        assert!(
            report.messages.is_empty(),
            "valid {text:?}: {:?}",
            report.messages
        );
        checked += 1;
    }
    for case in data["invalid"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| !skipped(c))
    {
        let text = case["text"].as_str().unwrap();
        let config = config(&case["options"]);
        let report = lint_text(text, &config, false).unwrap();
        let errors = case["errors"].as_array().unwrap();
        assert_eq!(
            report.messages.len(),
            errors.len(),
            "{text:?}: {:?}",
            report.messages
        );
        for (got, want) in report.messages.iter().zip(errors) {
            assert_eq!(got.message, want["message"].as_str().unwrap(), "{text:?}");
            let (line, column) = match want["index"].as_u64() {
                Some(index) => position(text, index as usize),
                None => (
                    want["line"].as_u64().unwrap_or(u64::from(got.line)) as u32,
                    want["column"].as_u64().unwrap_or(u64::from(got.column)) as u32,
                ),
            };
            assert_eq!((got.line, got.column), (line, column), "{text:?}");
        }
        let fixed = lint_text(text, &config, true).unwrap();
        assert_eq!(
            fixed.fixed.as_deref().unwrap_or(text),
            case["output"].as_str().unwrap(),
            "fix of {text:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, 13);
}
