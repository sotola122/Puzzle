//! `cargo run -p puzzle-dsl-wavedrom --example render -- in.json5 out.svg [--palette]`:
//! render one `WaveDrom` file with the wavedrom-cli default look (or the Puzzle palette and fonts).
#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line example"
)]

use puzzle_dsl_core::{Fonts, Output, Palette};
use puzzle_dsl_wavedrom::{Settings, render_json5};

#[allow(clippy::expect_used, reason = "invariant: readable input")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = args.as_slice() else {
        eprintln!("usage: render <in.json5> <out.svg> [--palette]");
        std::process::exit(2);
    };
    let settings = if rest.iter().any(|arg| arg == "--palette") {
        Settings::for_document(&Palette::blueprint(), &Fonts::default(), "")
    } else {
        Settings::default()
    };
    let source = std::fs::read_to_string(input).expect("readable input");
    match render_json5(&source, &settings) {
        Ok(rendered) => {
            let Output::Svg(svgs) = rendered.output else {
                unreachable!("WaveDrom renders SVG")
            };
            std::fs::write(output, &svgs[0].xml).expect("writable output");
        }
        Err(diagnostics) => {
            for diagnostic in &diagnostics {
                eprintln!("[{}] {}", diagnostic.code, diagnostic.message);
            }
            std::process::exit(1);
        }
    }
}
