//! The rules' own test suites.
//!
//! The cases in `data/ja-spacing.json` are the `valid` and `invalid` lists of
//! the test files in <https://github.com/textlint-ja/textlint-rule-preset-ja-spacing>
//! (packages/*/test/index-test.js, MIT licence, version 3.0.0), written out
//! as data. Each case is run with only its rule on.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_lint::{LintConfig, RuleSetting, lint_text};
use serde_json::Value;

mod common;
use common::position;

fn config(rule: &str, options: Option<&Value>) -> LintConfig {
    let setting = match options.and_then(Value::as_object) {
        Some(map) => RuleSetting::Options(map.clone()),
        None => RuleSetting::Enabled(true),
    };
    LintConfig {
        rules: [(rule.to_string(), setting)].into(),
        ..LintConfig::default()
    }
}

#[test]
fn upstream_cases() {
    let data: Value = serde_json::from_str(include_str!("data/ja-spacing.json")).unwrap();
    let mut checked = 0;
    for (name, cases) in data.as_object().unwrap() {
        let rule = &format!("ja-{name}");
        for case in cases["valid"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let report = lint_text(text, &config(rule, case.get("options")), false).unwrap();
            assert!(
                report.messages.is_empty(),
                "{rule}: valid {text:?} reported {:?}",
                report.messages
            );
            checked += 1;
        }
        for case in cases["invalid"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let config = config(rule, case.get("options"));
            let report = lint_text(text, &config, false).unwrap();
            let errors = case["errors"].as_array().unwrap();
            assert_eq!(
                report.messages.len(),
                errors.len(),
                "{rule}: {text:?} reported {:?}",
                report.messages
            );
            for (got, want) in report.messages.iter().zip(errors) {
                assert_eq!(
                    got.message,
                    want["message"].as_str().unwrap(),
                    "{rule}: {text:?}"
                );
                let (line, column) = match want["index"].as_u64() {
                    Some(index) => position(text, index as usize),
                    None => (
                        want["line"].as_u64().unwrap_or(u64::from(got.line)) as u32,
                        want["column"].as_u64().unwrap_or(u64::from(got.column)) as u32,
                    ),
                };
                assert_eq!((got.line, got.column), (line, column), "{rule}: {text:?}");
            }
            if let Some(output) = case["output"].as_str() {
                let fixed = lint_text(text, &config, true).unwrap();
                assert_eq!(
                    fixed.fixed.as_deref().unwrap_or(text),
                    output,
                    "{rule}: fix of {text:?}"
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} cases ran");
}
