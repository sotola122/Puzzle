//! Differential test of `assemble` against its Lean model (`verification/lean`,
//! `Puzzle.Include.assemble`), on generated include graphs.
//!
//! ```sh
//! (cd verification/lean && lake build puzzle-model)
//! PUZZLE_LEAN_MODEL=verification/lean/.lake/build/bin/puzzle-model \
//!   cargo test -p puzzle-doc --test lean_model -- --ignored
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use puzzle_doc::{Source, assemble};

const CASES: usize = 10_000;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const NAMES: &[&str] = &["index.md", "a.md", "b.md", "c.md", "d.md"];

/// Lines of a generated file. Text lines hold no image, so that `assemble`
/// leaves them as written, as the model does.
const LINES: &[&str] = &[
    "text",
    "段落の文",
    "",
    "",
    " ",
    "\t",
    "  x  ",
    "# 見出し",
    "[link](a.md)",
    "\u{3000}",
    "[include](a.md)",
    "[include](b.md)",
    "[include](c.md)",
    "[include](d.md)",
    "[include](index.md)",
    "[include](missing.md)",
    "[INCLUDE](<b.md>)",
    "  [Include](c.md \"Title\")  ",
    "[include](a.md \"t\")",
    "[include](d.md  \"\" )",
    "\u{3000}[include](a.md)\t",
    "[include](<a.md)",
    "[include](<>)",
    "[include](a.md) trailing",
    "x [include](a.md)",
    "[include](a b.md)",
    "[include]()",
    "[include](a.md \"t)",
    "[includes](a.md)",
    "```",
    "```html",
    "``` html extra",
    "~~~",
    "````",
    "``` x",
    "  ```",
    "``` a`b",
    "~~~~ ",
];

fn content(rng: &mut Rng) -> String {
    let newline = if rng.below(5) == 0 { "\r\n" } else { "\n" };
    let mut text = String::new();
    if rng.below(8) == 0 {
        text.push('\u{feff}');
    }
    let lines: Vec<&str> = (0..rng.below(8)).map(|_| rng.pick(LINES)).collect();
    text.push_str(&lines.join(newline));
    if rng.below(2) == 0 {
        text.push_str(newline);
    }
    text
}

/// Code points in decimal, joined by commas, or `-` when empty.
fn encode(s: &str) -> String {
    if s.is_empty() {
        return "-".to_owned();
    }
    s.chars()
        .map(|c| u32::from(c).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// What the model prints for one case.
fn rust_result(dir: &Path, files: &[(&str, String)]) -> Vec<String> {
    let src = dir.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(&src).unwrap();
    for (name, text) in files {
        fs::write(src.join(name), text).unwrap();
    }
    let entry = src.join("index.md");
    let source = Source {
        entry: &entry,
        target_root: dir,
        workspace_root: dir,
        expand: None,
    };
    match assemble(&source) {
        Ok(assembled) => {
            let mut line = format!("OK {}", encode(&assembled.text));
            for input in &assembled.inputs {
                line.push(' ');
                line.push_str(&encode(&file_name(input)));
            }
            vec![line]
        }
        Err(diags) => {
            let mut out = vec![format!("ERR {}", diags.len())];
            for d in &diags {
                let span = d.span.as_ref().expect("include diagnostics have a span");
                let mut line = match d.code {
                    "E_DOC_INCLUDE_CYCLE" => "D cycle".to_owned(),
                    "E_DOC_INCLUDE_NOT_FOUND" => "D not-found".to_owned(),
                    other => panic!("unexpected diagnostic {other}: {}", d.message),
                };
                write!(line, " {} {}", span.line, encode(&file_name(&span.file))).unwrap();
                if let Some(chain) = d.message.strip_prefix("circular include: ") {
                    for path in chain.split(" -> ") {
                        line.push(' ');
                        line.push_str(&encode(path.rsplit('/').next().unwrap()));
                    }
                }
                out.push(line);
            }
            out
        }
    }
}

fn run_model(model: &str, input: &str) -> String {
    let mut child = Command::new(model)
        .arg("include")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("cannot run {model}: {e}"));
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(output.status.success(), "{model} failed");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
#[ignore = "needs the Lean model: set PUZZLE_LEAN_MODEL to the puzzle-model binary"]
fn assemble_matches_the_lean_model() {
    let model = std::env::var("PUZZLE_LEAN_MODEL").expect("set PUZZLE_LEAN_MODEL");
    let dir = tempfile::tempdir().unwrap();
    let mut rng = Rng(0x1AC1_0DE5_0000_0001);
    let mut input = String::new();
    let mut expected: Vec<Vec<String>> = Vec::new();
    let mut cases = Vec::new();
    for _ in 0..CASES {
        let mut files: Vec<(&str, String)> = Vec::new();
        for (i, name) in NAMES.iter().enumerate() {
            if i == 0 || rng.below(4) != 0 {
                files.push((name, content(&mut rng)));
            }
        }
        writeln!(input, "I {}", files.len()).unwrap();
        for (name, text) in &files {
            writeln!(input, "{} {}", encode(name), encode(text)).unwrap();
        }
        expected.push(rust_result(dir.path(), &files));
        cases.push(files);
    }
    let actual = run_model(&model, &input);
    let mut actual = actual.lines();
    let mut mismatches = Vec::new();
    for (rust, files) in expected.iter().zip(&cases) {
        let head = actual.next().expect("a result per case");
        let more = head
            .strip_prefix("ERR ")
            .map_or(0, |k| k.parse::<usize>().unwrap());
        let mut lean = vec![head];
        lean.extend(actual.by_ref().take(more));
        if lean != *rust && mismatches.len() < 5 {
            mismatches.push(format!("{files:?}\n  Rust {rust:?}\n  Lean {lean:?}"));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    assert_eq!(actual.next(), None, "the model printed more results");
    // The generated graphs cover nested includes, cycles and missing files.
    let lines = || expected.iter().flatten();
    let nested = lines()
        .filter(|l| l.starts_with("OK ") && l.split(' ').count() > 3)
        .count();
    let cycles = lines().filter(|l| l.starts_with("D cycle")).count();
    let missing = lines().filter(|l| l.starts_with("D not-found")).count();
    assert!(
        nested > CASES / 20 && cycles > CASES / 20 && missing > CASES / 20,
        "nested {nested}, cycles {cycles}, missing {missing}"
    );
}
