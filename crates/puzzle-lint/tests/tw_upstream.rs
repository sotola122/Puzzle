//! The rules' own test suites, for the rules of
//! `textlint-rule-preset-ja-technical-writing`.
//!
//! `data/tw-upstream.json` holds the `valid` and `invalid` cases of the test
//! files of these rules, written out as data (MIT licences):
//! textlint-ja/textlint-rule-{max-ten, no-doubled-joshi, no-doubled-conjunction,
//! no-doubled-conjunctive-particle-ga, no-double-negative-ja, no-dropping-the-ra,
//! no-mix-dearu-desumasu, ja-no-mixed-period, ja-no-weak-phrase,
//! ja-no-successive-word, ja-no-abusage, ja-no-redundant-expression,
//! max-kanji-continuous-len, no-nfd, no-hankaku-kana, ja-unnatural-alphabet,
//! preset-JTF-style (rule 2.2.2)} and textlint-rule/textlint-rule-{sentence-length,
//! max-comma, no-exclamation-question-mark, no-zero-width-spaces,
//! no-unmatched-pair}. The key `preset-jtf-style` is the rule
//! `arabic-kanji-numbers`.
//!
//! Each case runs with only its rule on. Cases that need the morphological
//! analysis dictionary run when the environment variable `PUZZLE_TEST_DICT`
//! names a vibrato-compiled IPADIC (`system.dic` or `system.dic.zst`) and are
//! skipped, not failed, when it is not set. A few cases that the test files
//! pin to behaviour of other versions of the rules are listed in `EXCLUDED`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::path::PathBuf;

use puzzle_lint::{LintConfig, RuleSetting, lint_text};
use serde_json::Value;

mod common;
use common::position;

/// Rules that read morphemes.
const NEEDS_DICTIONARY: [&str; 10] = [
    "max-ten",
    "no-doubled-joshi",
    "no-doubled-conjunction",
    "no-doubled-conjunctive-particle-ga",
    "no-double-negative-ja",
    "no-dropping-the-ra",
    "no-mix-dearu-desumasu",
    "ja-no-weak-phrase",
    "ja-no-successive-word",
    "ja-no-abusage",
];

/// Cases (rule, start of the text) that the installed versions of the rules
/// answer differently from their repositories' test files.
const EXCLUDED: &[(&str, &str)] = &[];

fn dictionary() -> Option<PathBuf> {
    std::env::var_os("PUZZLE_TEST_DICT").map(PathBuf::from)
}

fn rule_id(key: &str) -> &str {
    if key == "preset-jtf-style" {
        "arabic-kanji-numbers"
    } else {
        key
    }
}

#[test]
fn upstream_cases() {
    let data: Value = serde_json::from_str(include_str!("data/tw-upstream.json")).unwrap();
    let dictionary = dictionary();
    let mut failures = Vec::new();
    let (mut ran, mut skipped) = (0, 0);
    for (key, cases) in data.as_object().unwrap() {
        let id = rule_id(key);
        let needs = NEEDS_DICTIONARY.contains(&id) || id == "ja-no-redundant-expression";
        for case in cases.as_array().unwrap() {
            let text = case["text"].as_str().unwrap_or_default();
            if text.is_empty()
                || case["ext"].as_str().is_some_and(|e| e != ".md")
                || EXCLUDED
                    .iter()
                    .any(|(r, t)| *r == id && text.starts_with(t))
            {
                continue;
            }
            if needs && dictionary.is_none() {
                skipped += 1;
                continue;
            }
            ran += 1;
            let setting = match case["options"].as_object() {
                Some(map) => RuleSetting::Options(map.clone()),
                None => RuleSetting::Enabled(true),
            };
            let config = LintConfig {
                rules: [(id.to_string(), setting)].into(),
                dictionary: dictionary.clone(),
                ..LintConfig::default()
            };
            let report = match lint_text(text, &config, false) {
                Ok(r) => r,
                Err(e) => {
                    failures.push(format!("{id}: {text:?}: {e:?}"));
                    continue;
                }
            };
            let mut got: Vec<_> = report
                .messages
                .iter()
                .map(|m| (m.line, m.column, m.message.clone()))
                .collect();
            got.sort_by_key(|(l, c, _)| (*l, *c));
            let errors = case["errors"].as_array().cloned().unwrap_or_default();
            if got.len() != errors.len() {
                failures.push(format!(
                    "{id}: {text:?}: got {got:?}, want {} errors {errors:?}",
                    errors.len()
                ));
                continue;
            }
            for (g, want) in got.iter().zip(&errors) {
                if let Some(message) = want["message"].as_str()
                    && g.2 != message
                {
                    failures.push(format!(
                        "{id}: {text:?}: message {:?}, want {message:?}",
                        g.2
                    ));
                }
                let at = match want["index"].as_u64() {
                    Some(index) => Some(position(text, index as usize)),
                    None => match (want["line"].as_u64(), want["column"].as_u64()) {
                        (Some(l), Some(c)) => Some((l as u32, c as u32)),
                        _ => None,
                    },
                };
                if let Some(at) = at
                    && (g.0, g.1) != at
                {
                    failures.push(format!("{id}: {text:?}: at {:?}, want {at:?}", (g.0, g.1)));
                }
            }
            if let Some(output) = case["output"].as_str() {
                let fixed = lint_text(text, &config, true).unwrap();
                let fixed = fixed.fixed.as_deref().unwrap_or(text);
                if fixed != output {
                    failures.push(format!("{id}: {text:?}: fixed {fixed:?}, want {output:?}"));
                }
            }
        }
    }
    eprintln!("ran {ran} cases, skipped {skipped} (set PUZZLE_TEST_DICT to run them)");
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
