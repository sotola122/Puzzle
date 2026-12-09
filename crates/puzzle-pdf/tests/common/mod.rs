#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use puzzle_pdf::{FontSet, Pdf, PdfJob, PdfStandard};
use puzzle_theme::{FontFamilies, Roots, TemplateInputs, Theme};

pub struct Env {
    pub theme: Theme,
    pub fonts: FontSet,
}

/// The bundled theme and its bundled fonts only, so the tests do not depend on the host.
pub static ENV: LazyLock<Env> = LazyLock::new(|| {
    let theme = puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).unwrap();
    let fonts = FontSet::load_isolated(&theme, &[], &bundled_families()).unwrap();
    Env { theme, fonts }
});

pub fn bundled_families() -> Vec<String> {
    vec!["Inter".into(), "Intel One Mono".into()]
}

pub fn inputs(title: &str) -> TemplateInputs {
    let mut inputs = TemplateInputs::from_theme(&ENV.theme, title);
    inputs.fonts = FontFamilies {
        body: vec!["Inter".into()],
        heading: vec!["Inter".into()],
        mono: vec!["Intel One Mono".into()],
    };
    inputs
}

/// A scratch directory with `gen/`, `target/` and `workspace/` below it.
pub struct Scratch {
    pub base: PathBuf,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("puzzle-pdf")
            .join(name);
        let _ = std::fs::remove_dir_all(&base);
        for dir in ["gen", "target", "workspace"] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
        }
        Scratch { base }
    }

    pub fn roots(&self) -> (PathBuf, PathBuf, PathBuf) {
        (
            self.base.join("target"),
            self.base.join("gen"),
            self.base.join("workspace"),
        )
    }

    pub fn write(&self, rel: &str, content: &str) {
        let path = self.base.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

pub fn svg(width: u32, height: u32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}px\" height=\"{height}px\" viewBox=\"0 0 {width} {height}\"><rect width=\"{width}\" height=\"{height}\" fill=\"#e8eef7\"/></svg>"
    )
}

pub struct Options<'a> {
    pub standard: Option<PdfStandard>,
    pub timestamp: Option<i64>,
    pub inputs: Option<&'a TemplateInputs>,
}

pub const TS: i64 = 1_796_515_200; // 2026-12-06T00:00:00Z

#[allow(
    clippy::needless_pass_by_value,
    reason = "call sites build the options inline"
)]
pub fn render_with(
    scratch: &Scratch,
    body: &str,
    options: Options,
) -> Result<Pdf, puzzle_diag::Diagnostics> {
    let (target, generated, workspace) = scratch.roots();
    let default_inputs = inputs("Test Document");
    let job = PdfJob {
        body,
        inputs: options.inputs.unwrap_or(&default_inputs),
        theme: &ENV.theme,
        fonts: &ENV.fonts,
        roots: Roots {
            target: &target,
            generated: &generated,
            workspace: &workspace,
        },
        standard: options.standard,
        timestamp: options.timestamp,
    };
    puzzle_pdf::render(&job)
}

pub fn render(scratch: &Scratch, body: &str) -> Result<Pdf, puzzle_diag::Diagnostics> {
    render_with(
        scratch,
        body,
        Options {
            standard: None,
            timestamp: Some(TS),
            inputs: None,
        },
    )
}

pub const BODY: &str = "= First chapter\n\nSome body text.\n\n== Section\n\nMore text.\n";

pub fn find(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}
