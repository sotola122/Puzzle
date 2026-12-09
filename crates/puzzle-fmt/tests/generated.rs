//! Idempotence over generated documents. The generator is deterministic.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::format_push_string,
    clippy::format_collect,
    reason = "integration tests fail by panicking and build expected text with format!"
)]

use puzzle_fmt::{FormatConfig, ListMarker, NumberMode, NumberStyle, format, unnumber};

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
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

const WORDS: &[&str] = &[
    "alpha",
    "beta",
    "通信仕様",
    "レジスタ",
    "概要",
    "Reset",
    "timeout",
    "接続の確立",
    "値は 0x10",
    "`code`",
    "*強調*",
    "**太字**",
    "_em_",
    "[link](a.md)",
    "2026年",
    "5G",
    "1.5GHz",
    "end.",
    "。",
    "、",
];

fn sentence(rng: &mut Rng) -> String {
    let n = 1 + rng.below(4);
    (0..n)
        .map(|_| rng.pick(WORDS))
        .collect::<Vec<_>>()
        .join(if rng.chance(50) { " " } else { "" })
}

fn paragraph(rng: &mut Rng) -> String {
    let mut text = String::new();
    if rng.chance(30) {
        text.push_str(rng.pick(&["1.1 ", "2.3.4 ", "1.2.", "3.14 "]));
    }
    text.push_str(&sentence(rng));
    for _ in 0..rng.below(3) {
        text.push_str(rng.pick(&["\n", "  \n", "\\\n"]));
        text.push_str(&sentence(rng));
    }
    text
}

fn list(rng: &mut Rng, indent: usize, depth: usize) -> String {
    let ordered = rng.chance(40);
    let pad = " ".repeat(indent);
    let loose = rng.chance(25);
    let count = 1 + rng.below(4);
    let marker = rng.pick(&["-", "*", "+"]);
    let start = rng.below(12);
    let same = rng.chance(50);
    let delim = rng.pick(&[".", ")"]);
    let mut out = String::new();
    for i in 0..count {
        let m = if ordered {
            let n = if same {
                start
            } else {
                start + i * (1 + rng.below(2))
            };
            format!("{n}{delim} ")
        } else {
            format!("{marker} ")
        };
        out.push_str(&format!("{pad}{m}{}", sentence(rng)));
        out.push('\n');
        let inner = " ".repeat(indent + m.len());
        if rng.chance(25) {
            out.push_str(&format!("{inner}{}\n", sentence(rng)));
        }
        if rng.chance(15) {
            let fence = rng.pick(&["```", "~~~"]);
            out.push_str(&format!("\n{inner}{fence}\n{inner}- not a list\n{inner}# not a heading\n{inner}   1. x\n{inner}{fence}\n"));
        }
        if depth < 2 && rng.chance(30) {
            out.push_str(&list(rng, indent + m.len(), depth + 1));
        }
        if loose && i + 1 < count {
            out.push('\n');
        }
    }
    out
}

fn table(rng: &mut Rng) -> String {
    let rows = 1 + rng.below(3);
    let mut out = String::from("| 項目 | 説明 |\n|--|:-:|\n");
    for _ in 0..rows {
        out.push_str(&format!(
            "| {} | {} |\n",
            rng.pick(&["あ", "abc", "値", "x"]),
            rng.pick(&["いろは", "long text here", "1.2"])
        ));
    }
    out
}

fn block(rng: &mut Rng) -> String {
    match rng.below(14) {
        0..=2 => {
            let level = 1 + rng.below(6);
            let mut text = "#".repeat(level);
            text.push(' ');
            if rng.chance(30) {
                text.push_str(rng.pick(&["1. ", "1.2 ", "3.1.4. "]));
            }
            if rng.chance(10) {
                // A heading with an anchor and no title.
                text.push_str("{#anchor-1}");
            } else {
                text.push_str(&sentence(rng));
                if rng.chance(20) {
                    text.push_str(" {#anchor-1}");
                }
            }
            text
        }
        3..=5 => paragraph(rng),
        6 | 7 => list(rng, 0, 0),
        8 => format!(
            "```{}\n{}\n  - x\n# y\n\n```",
            rng.pick(&["", "sh", "mermaid"]),
            sentence(rng)
        ),
        9 => table(rng),
        10 => format!(
            "> {}\n> - {}\n> 1. {}",
            sentence(rng),
            sentence(rng),
            sentence(rng)
        ),
        11 => format!("<div>\n  <b>{}</b>\n</div>", sentence(rng)),
        12 => rng
            .pick(&["---", "***", "<!-- pdf-table: compact -->"])
            .to_owned(),
        _ => format!("{}\n{}", sentence(rng), rng.pick(&["===", "---"])),
    }
}

fn document(rng: &mut Rng) -> String {
    let mut out = String::new();
    if rng.chance(25) {
        out.push_str("---\ntitle: 仕様\nitems:\n  - a\n# comment\n---\n\n");
    }
    for _ in 0..=rng.below(8) {
        out.push_str(&block(rng));
        out.push_str(rng.pick(&["\n\n", "\n\n", "\n\n\n", "\n"]));
    }
    if rng.chance(30) {
        out = out.replace('\n', "\r\n");
    }
    out
}

fn configs() -> Vec<FormatConfig> {
    let mut all = Vec::new();
    for list_marker in [ListMarker::Dash, ListMarker::Star, ListMarker::Plus] {
        for numbering_style in [NumberStyle::Dotted, NumberStyle::Plain] {
            all.push(FormatConfig {
                list_marker,
                numbering_depth: 1 + (all.len() % 5) as u8,
                numbering_style,
            });
        }
    }
    all
}

#[test]
fn format_is_idempotent_on_generated_documents() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut failures = Vec::new();
    for case in 0..70 {
        let doc = document(&mut rng);
        for config in configs() {
            for mode in [
                NumberMode::Keep,
                NumberMode::Add,
                NumberMode::Update,
                NumberMode::Remove,
            ] {
                let once = format(&doc, &config, mode);
                let twice = format(&once, &config, mode);
                if once != twice {
                    failures.push(format!("case {case} {config:?} {mode:?}\n--- input\n{doc}\n--- once\n{once}\n--- twice\n{twice}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures; first:\n{}",
        failures.len(),
        failures[0]
    );
}

#[test]
fn unnumber_is_idempotent_on_generated_documents() {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    for case in 0..400 {
        let doc = document(&mut rng);
        let once = unnumber(&doc);
        assert_eq!(once, unnumber(&once), "case {case}\n{doc}");
    }
}
