//! The real thing: a PDF compiled by `puzzle-pdf` with the bundled theme and its fonts.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use puzzle_pdf::{FontSet, PdfJob};
use puzzle_theme::{FontFamilies, Roots, TemplateInputs, Theme};
use puzzle_verify::{render_page_png, verify};

const TITLE: &str = "Verify Target";
/// 2026-12-06T00:00:00Z.
const TS: i64 = 1_796_515_200;
const BODY: &str = "= Chapter One\n\nBody text for the verifier.\n\n\
                    == Section One\n\nMore text under the section.\n";

struct Env {
    theme: Theme,
    fonts: FontSet,
}

static ENV: LazyLock<Env> = LazyLock::new(|| {
    let theme = puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).expect("bundled theme");
    let fonts = FontSet::load_isolated(
        &theme,
        &[],
        &["Inter".to_owned(), "Intel One Mono".to_owned()],
    )
    .expect("bundled fonts");
    Env { theme, fonts }
});

/// Rendered once and shared: the tests of this file run in parallel.
static PDF: LazyLock<PathBuf> = LazyLock::new(|| render("short", TITLE));

/// A title long enough to wrap on the cover, with a hyphenated word the line breaks inside, and
/// ` / ` and parentheses in the middle.
const WRAPPING_TITLE: &str =
    "Fictional CLI (fictional-provisioning-station / fictional-provisioning-station-test) Manual";
static WRAPPED_PDF: LazyLock<PathBuf> = LazyLock::new(|| render("wrapped", WRAPPING_TITLE));

fn scratch(name: &str) -> PathBuf {
    // nextest runs each test in its own process; a shared directory would be deleted under a
    // sibling process while it reads the PDF. Within one process, each PDF has its own name.
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("puzzle-verify/rendered")
        .join(std::process::id().to_string())
        .join(name);
    let _ = std::fs::remove_dir_all(&base);
    for dir in ["target", "gen", "workspace"] {
        std::fs::create_dir_all(base.join(dir)).expect("scratch directory");
    }
    base
}

fn render(name: &str, title: &str) -> PathBuf {
    let base = scratch(name);
    let mut inputs = TemplateInputs::from_theme(&ENV.theme, title);
    // The template writes its table-of-contents heading in Japanese. The bundled fonts have no
    // CJK glyphs, so the isolated font set can only set the body, and the heading would be a
    // missing glyph. The check is unaffected: the title on the cover is ASCII.
    inputs.toc_depth = 0;
    inputs.fonts = FontFamilies {
        body: vec!["Inter".to_owned()],
        heading: vec!["Inter".to_owned()],
        mono: vec!["Intel One Mono".to_owned()],
    };
    let job = PdfJob {
        body: BODY,
        inputs: &inputs,
        theme: &ENV.theme,
        fonts: &ENV.fonts,
        roots: Roots {
            target: &base.join("target"),
            generated: &base.join("gen"),
            workspace: &base.join("workspace"),
        },
        standard: None,
        timestamp: Some(TS),
    };
    let pdf = puzzle_pdf::render(&job).expect("the bundled theme compiles");
    assert!(
        pdf.pages >= 2,
        "the cover and the body are at least two pages"
    );
    let path = base.join("document.pdf");
    std::fs::write(&path, &pdf.bytes).expect("the PDF is writable");
    path
}

#[test]
fn a_bundled_theme_pdf_passes_every_check() {
    let report = verify(&PDF, TITLE);

    assert!(report.ok(), "{:#?}", report.checks);
    assert_eq!(report.checks.len(), 7);
    assert!(report.diagnostics().is_empty());
}

#[test]
fn a_title_that_wraps_on_the_cover_is_found() {
    let report = verify(&WRAPPED_PDF, WRAPPING_TITLE);

    assert!(report.ok(), "{:#?}", report.checks);
}

#[test]
fn another_title_is_not_found_in_the_wrapped_cover() {
    let report = verify(
        &WRAPPED_PDF,
        "Fictional Provisioning CLI (beta-tool / beta-tool-test)",
    );

    let text = report.checks.iter().find(|check| check.name == "text");
    assert!(
        !text.expect("the text check ran").ok,
        "{:#?}",
        report.checks
    );
}

#[test]
fn the_first_page_renders_at_seventy_two_dpi() {
    let png = render_page_png(&PDF, 1, 72.0).expect("the page renders");

    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "a PNG signature");
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    // A4 is 595.28 x 841.89 pt; hayro truncates the raster size to whole pixels.
    assert_eq!(width, 595);
    assert_eq!(height, 841);
}

#[test]
fn a_page_outside_the_document_is_rejected() {
    let error = render_page_png(&PDF, 0, 72.0).expect_err("page 0 does not exist");
    assert_eq!(error.len(), 1);
    assert!(
        error
            .iter()
            .next()
            .expect("one diagnostic")
            .message
            .contains("out of range"),
        "{error:?}"
    );
}
