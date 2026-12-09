//! Differential test of `sections::rewrite` against its Lean model
//! (`verification/lean`, `Puzzle.Headings.plan`), on generated heading lines.
//!
//! ```sh
//! (cd verification/lean && lake build puzzle-model)
//! PUZZLE_LEAN_MODEL=verification/lean/.lake/build/bin/puzzle-model \
//!   cargo test -p puzzle-fmt --lib -- --ignored model_check
//! ```

use std::fmt::Write as _;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::numbering::LEVELS;
use crate::sections::rewrite;
use crate::{NumberMode, NumberStyle};

const CASES: usize = 20_000;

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

const BLANKS: &[&str] = &[
    "", " ", " ", "  ", "\t", "\u{3000}", " \u{a0}", "\u{85}", "\r",
];

const PIECES: &[&str] = &[
    "1.",
    "1.2",
    "2.3.1.",
    "10",
    "1.2.",
    "0",
    "007.",
    "1..2",
    ".5",
    "1.x",
    "5G",
    "1.5GHz",
    "2026年",
    "3.14",
    "4294967295.",
    "1.2.3.4.5.6.",
    "1.2.3",
    "1.2.3.4",
    "1.2.3.4.5.",
    "1. 1.",
    " ",
    "  ",
    "\t",
    "\u{3000}",
    "\r",
    "\u{a0}",
    "概要",
    "Intro",
    "a",
    "x y",
    "#",
    "##",
    "}",
    "{",
    "{#",
    "#}",
    "-",
    "{#id}",
    "{#a-b_c}",
    "{#}",
    "{#bad id}",
    "{#日本}",
    "{#x}{#y}",
    " {#z}",
    "{#a}  ",
    "{# a}",
    "{#A9}",
];

fn heading_line(rng: &mut Rng) -> (usize, String) {
    let hashes = if rng.below(10) == 0 {
        rng.below(8)
    } else {
        2 + rng.below(5)
    };
    let level = if rng.below(10) == 0 {
        1 + rng.below(6)
    } else {
        hashes.clamp(1, 6)
    };
    let mut line = "#".repeat(hashes);
    line.push_str(rng.pick(BLANKS));
    for _ in 0..rng.below(5) {
        line.push_str(rng.pick(PIECES));
    }
    if rng.below(5) == 0 {
        line.push_str(rng.pick(BLANKS));
    }
    (level, line)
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

fn run_model(model: &str, command: &str, input: &str) -> String {
    let mut child = Command::new(model)
        .arg(command)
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
fn sections_match_the_lean_model() {
    let model = std::env::var("PUZZLE_LEAN_MODEL").expect("set PUZZLE_LEAN_MODEL");
    let mut rng = Rng(0x5EC7_1045_0000_0001);
    let modes = [
        NumberMode::Keep,
        NumberMode::Add,
        NumberMode::Update,
        NumberMode::Remove,
    ];
    let mut input = String::new();
    let mut expected = Vec::new();
    let mut cases = Vec::new();
    for _ in 0..CASES {
        let mode = rng.below(4);
        let depth = rng.below(8) as u8;
        let style = rng.below(2);
        let headings: Vec<(usize, String)> =
            (0..rng.below(12)).map(|_| heading_line(&mut rng)).collect();
        writeln!(input, "C {mode} {depth} {style} {}", headings.len()).unwrap();
        let number_style = [NumberStyle::Dotted, NumberStyle::Plain][style];
        let mut counters = [0u32; LEVELS];
        for (level, line) in &headings {
            writeln!(input, "{level} {}", encode(line)).unwrap();
            let out = rewrite(
                line,
                *level,
                modes[mode],
                depth,
                number_style,
                &mut counters,
            );
            expected.push(match out {
                None => "N".to_owned(),
                Some(new) => format!("S {}", encode(&new)),
            });
            cases.push((mode, depth, style, *level, line.clone()));
        }
    }
    let actual = run_model(&model, "sections", &input);
    let actual: Vec<&str> = actual.lines().collect();
    assert_eq!(actual.len(), expected.len(), "number of results");
    let mismatches: Vec<String> = expected
        .iter()
        .zip(&actual)
        .zip(&cases)
        .filter(|((rust, lean), _)| rust != *lean)
        .take(10)
        .map(|((rust, lean), case)| format!("{case:?}: Rust {rust}, Lean {lean}"))
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    // Both outcomes occur often enough for the comparison to mean something.
    let rewrites = expected.iter().filter(|e| e.starts_with('S')).count();
    assert!(
        rewrites > expected.len() / 5 && rewrites < expected.len() * 4 / 5,
        "{rewrites} rewrites of {} headings",
        expected.len()
    );
}
