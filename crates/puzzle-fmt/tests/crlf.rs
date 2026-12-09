//! Sources written on Windows use CRLF line breaks. `format` gives the same
//! text for them as for LF text (its output always uses LF); `unnumber`
//! returns the line breaks as written.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::path::PathBuf;

use puzzle_fmt::{FormatConfig, NumberMode, format, unnumber};

fn fixtures() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut all: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
            (name, text)
        })
        .collect();
    all.sort();
    assert!(all.len() >= 6);
    all
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

#[test]
fn format_of_crlf_text_equals_the_format_of_lf_text() {
    let config = FormatConfig::default();
    for (name, text) in fixtures() {
        for mode in [
            NumberMode::Keep,
            NumberMode::Add,
            NumberMode::Update,
            NumberMode::Remove,
        ] {
            let lf = format(&text, &config, mode);
            assert!(!lf.contains('\r'), "{name} {mode:?}");
            assert_eq!(format(&crlf(&text), &config, mode), lf, "{name} {mode:?}");
        }
    }
}

#[test]
fn unnumber_of_crlf_text_is_the_crlf_of_unnumber_of_lf_text() {
    for (name, text) in fixtures() {
        let lf = unnumber(&text);
        let windows = unnumber(&crlf(&text));
        assert_eq!(windows, crlf(&lf), "{name}");
    }
}
