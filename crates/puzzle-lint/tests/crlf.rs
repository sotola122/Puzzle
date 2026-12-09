//! Sources written on Windows use CRLF line breaks. The findings are the same
//! as for LF text, at the same lines and columns, and a fix keeps the line
//! breaks it was given.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::path::{Path, PathBuf};

use puzzle_lint::{LintConfig, Message, Preset, lint_text};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/corpus")
}

fn config() -> LintConfig {
    LintConfig {
        presets: vec![Preset::JaSpacing],
        prh: vec![corpus().join("prh-corpus.yml")],
        ..LintConfig::default()
    }
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

fn sources() -> Vec<(String, String)> {
    ["spacing.md", "prh.md", "section-refs.md"]
        .iter()
        .map(|name| {
            let text = std::fs::read_to_string(corpus().join(name))
                .unwrap()
                .replace("\r\n", "\n");
            (name.to_string(), text)
        })
        .collect()
}

fn summary(messages: &[Message]) -> Vec<(String, u32, u32, String)> {
    messages
        .iter()
        .map(|m| (m.rule.clone(), m.line, m.column, m.message.clone()))
        .collect()
}

#[test]
fn findings_of_crlf_text_equal_those_of_lf_text() {
    for (name, text) in sources() {
        let lf = lint_text(&text, &config(), false).unwrap();
        let windows = lint_text(&crlf(&text), &config(), false).unwrap();
        assert!(!lf.messages.is_empty(), "{name} has findings");
        assert_eq!(summary(&windows.messages), summary(&lf.messages), "{name}");
    }
}

#[test]
fn a_fix_of_crlf_text_is_the_crlf_of_the_fix_of_lf_text() {
    for (name, text) in sources() {
        let lf = lint_text(&text, &config(), true).unwrap();
        let windows = lint_text(&crlf(&text), &config(), true).unwrap();
        let want = lf.fixed.as_deref().unwrap_or(&text);
        let got = windows.fixed.unwrap_or_else(|| crlf(&text));
        assert_eq!(got, crlf(want), "{name}");
    }
}
