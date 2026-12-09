#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]
mod common;

use std::path::Path;

use common::{Fixture, write};
use puzzle_diag::codes;
use puzzle_verify::{Check, VerifyReport, verify};

fn check<'a>(report: &'a VerifyReport, name: &str) -> &'a Check {
    report
        .checks
        .iter()
        .find(|check| check.name == name)
        .unwrap_or_else(|| panic!("check {name} is missing from {:?}", report.checks))
}

#[test]
fn a_missing_file_is_the_only_check() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("puzzle-verify")
        .join("does-not-exist.pdf");
    let report = verify(&path, "Sample");

    assert_eq!(report.checks.len(), 1);
    assert_eq!(report.checks[0].name, "file");
    assert!(!report.checks[0].ok);
    assert!(report.checks[0].detail.contains("not found"));

    let diagnostics = report.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = diagnostics.iter().next().expect("one diagnostic");
    assert_eq!(diagnostic.code, codes::E_VERIFY_FAILURE);
    assert!(diagnostic.message.starts_with("file: "));
}

#[test]
fn bytes_that_are_not_a_pdf_fail_parsing() {
    let path = write("garbage.pdf", b"this is not a PDF file");
    let report = verify(&path, "Sample");

    assert_eq!(report.checks.len(), 2);
    assert!(check(&report, "file").ok);
    assert!(!check(&report, "parse").ok);
    assert!(check(&report, "parse").detail.starts_with("cannot read: "));
    assert_eq!(report.diagnostics().len(), 1);
}

#[test]
fn a_single_page_fails_the_page_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.text("F1", "(Sample)");
    let path = write("one-page.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(!check(&report, "pages").ok);
    assert_eq!(
        check(&report, "pages").detail,
        "1 pages, at least 2 required"
    );
    assert_eq!(report.failed().count(), report.diagnostics().len());
}

#[test]
fn a_pdf_without_bookmarks_fails_the_outline_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.page();
    let path = write("no-outline.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(check(&report, "pages").ok);
    assert!(!check(&report, "outline").ok);
    assert_eq!(check(&report, "outline").detail, "no bookmarks");
}

#[test]
fn a_pdf_with_a_bookmark_passes_the_outline_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.text("F1", "(Sample)");
    fixture.page();
    fixture.outline("Chapter");
    let path = write("outline.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(check(&report, "outline").ok, "{:?}", report.checks);
    assert_eq!(check(&report, "outline").detail, "1 bookmarks");
}

#[test]
fn a_font_without_a_descriptor_fails_the_font_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    let path = write("helvetica.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(!check(&report, "fonts").ok);
    assert!(
        check(&report, "fonts").detail.contains("Helvetica"),
        "{}",
        check(&report, "fonts").detail
    );
}

#[test]
fn a_type0_font_without_a_font_file_fails_the_font_check() {
    let mut fixture = Fixture::new();
    fixture.type0("F1", false, &[(1, "Sample")]);
    fixture.page();
    fixture.text("F1", "<0001>");
    let path = write("type0-no-font-file.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(!check(&report, "fonts").ok);
    assert!(
        check(&report, "fonts").detail.contains("Fixture"),
        "{}",
        check(&report, "fonts").detail
    );
}

#[test]
fn a_font_inside_a_form_xobject_is_checked() {
    let mut fixture = Fixture::new();
    fixture.page();
    fixture.form_with_helvetica("F1");
    let path = write("form-font.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(!check(&report, "fonts").ok);
    assert!(
        check(&report, "fonts").detail.contains("Helvetica"),
        "{}",
        check(&report, "fonts").detail
    );
}

#[test]
fn a_type0_font_with_a_font_file_passes_the_font_check() {
    let mut fixture = Fixture::new();
    fixture.type0("F1", true, &[(1, "Sample")]);
    fixture.page();
    fixture.text("F1", "<0001>");
    let path = write("type0-font-file.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(check(&report, "fonts").ok, "{:?}", report.checks);
    assert_eq!(check(&report, "fonts").detail, "1 fonts, all embedded");
}

#[test]
fn a_title_in_the_text_passes_the_text_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.text("F1", "(Sample Title)");
    let path = write("title.pdf", &fixture.save());

    let report = verify(&path, "Sample Title");

    assert!(check(&report, "text").ok, "{:?}", report.checks);
    assert!(check(&report, "text-encoding").ok);
    assert_eq!(check(&report, "text-encoding").detail, "no U+FFFD");
}

#[test]
fn a_missing_title_fails_the_text_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.text("F1", "(Sample)");
    let path = write("missing-title.pdf", &fixture.save());

    let report = verify(&path, "Another Title");

    assert!(!check(&report, "text").ok);
    assert!(
        check(&report, "text").detail.contains("Another Title"),
        "{}",
        check(&report, "text").detail
    );
    assert!(check(&report, "text-encoding").ok);
}

#[test]
fn a_title_from_a_to_unicode_map_is_found() {
    let mut fixture = Fixture::new();
    fixture.type0("F1", true, &[(1, "Verify Target")]);
    fixture.page();
    fixture.text("F1", "<0001>");
    let path = write("to-unicode.pdf", &fixture.save());

    let report = verify(&path, "Verify Target");

    assert!(check(&report, "text").ok, "{:?}", report.checks);
}

#[test]
fn a_replacement_character_fails_the_encoding_check() {
    let mut fixture = Fixture::new();
    fixture.type0("F1", true, &[(1, "\u{FFFD}")]);
    fixture.page();
    fixture.text("F1", "<0001>");
    let path = write("replacement.pdf", &fixture.save());

    let report = verify(&path, "Sample");

    assert!(!check(&report, "text-encoding").ok);
    assert_eq!(
        check(&report, "text-encoding").detail,
        "replacement character (U+FFFD) on page 1"
    );
}

#[test]
fn an_empty_title_fails_the_text_check() {
    let mut fixture = Fixture::new();
    fixture.helvetica("F1");
    fixture.page();
    fixture.text("F1", "(Sample)");
    let path = write("empty-title.pdf", &fixture.save());

    let report = verify(&path, "  ");

    assert!(!check(&report, "text").ok);
    assert_eq!(check(&report, "text").detail, "title is empty");
    assert!(check(&report, "text-encoding").ok);
}

/// A cover title that mixes scripts and wraps. The bundled fonts have no CJK glyphs, so the PDF
/// is built with `lopdf` in the shape `pdf_oxide` extracted from a real Typst cover: this title
/// comes out as `テスト装置 CLI\n（tool-a / tool-atest）設計書`, with a space at the script
/// boundary, a line break at the wrap and the hyphen at the end of a run gone.
const MIXED_TITLE: &str = "テスト装置CLI（tool-a / tool-a-test）設計書";

/// Builds a PDF whose first page sets `MIXED_TITLE` over three lines with a CJK font and a
/// Latin font, breaking after `tool-a-`.
fn mixed_script_pdf(name: &str) -> std::path::PathBuf {
    let mut fixture = Fixture::new();
    fixture.type0("F1", true, &[(1, "テスト装置"), (2, "（"), (3, "）設計書")]);
    fixture.helvetica("F2");
    fixture.page();
    fixture.content(
        b"BT 20 TL 72 720 Td /F1 20 Tf <0001> Tj /F2 20 Tf (CLI) Tj T* \
          /F1 20 Tf <0002> Tj /F2 20 Tf (tool-a / tool-a-) Tj T* \
          (test) Tj /F1 20 Tf <0003> Tj ET",
    );
    fixture.page();
    write(name, &fixture.save())
}

#[test]
fn a_title_split_by_script_and_line_is_found() {
    let path = mixed_script_pdf("mixed-script.pdf");

    let report = verify(&path, MIXED_TITLE);

    assert!(check(&report, "text").ok, "{:?}", report.checks);
}

#[test]
fn the_title_written_with_full_width_forms_is_found() {
    let path = mixed_script_pdf("mixed-script-full-width.pdf");

    let report = verify(&path, "テスト装置ＣＬＩ(tool-a　/　tool-a-test)設計書");

    assert!(check(&report, "text").ok, "{:?}", report.checks);
}

#[test]
fn a_different_title_is_not_found_in_the_mixed_script_cover() {
    let path = mixed_script_pdf("mixed-script-other.pdf");

    let report = verify(&path, "テスト装置CLI（tool-b / tool-b-test）設計書");

    assert!(!check(&report, "text").ok, "{:?}", report.checks);
}
