#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]
mod common;

use std::path::{Path, PathBuf};

use puzzle_diag::codes;
use puzzle_pdf::FontSet;

fn theme() -> puzzle_theme::Theme {
    puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).unwrap()
}

#[test]
fn the_bundled_fonts_are_enough_for_the_bundled_families() {
    let theme = theme();
    let set = FontSet::load_isolated(&theme, &[], &common::bundled_families()).unwrap();
    assert!(set.has_family("Inter"));
    assert!(set.has_family("intel one mono"));
    assert!(!set.has_family("Noto Serif CJK JP"));
}

#[test]
fn the_sans_designs_need_no_system_font() {
    for id in ["blueprint", "datasheet", "report"] {
        let theme = puzzle_theme::resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap();
        FontSet::load_isolated(&theme, &[], &theme.tokens().fonts.all()).expect(id);
    }
}

/// Without a bold face, Typst draws bold code in Regular and reports nothing.
#[test]
fn bold_code_uses_a_bundled_bold_face() {
    let scratch = common::Scratch::new("bold-code");
    let pdf = common::render(&scratch, "= Chapter\n\n`plain` and *`bold`*\n").unwrap();
    assert!(common::find(&pdf.bytes, "IntelOneMono-Regular"));
    assert!(common::find(&pdf.bytes, "IntelOneMono-Bold"));
}

#[test]
fn a_missing_family_names_the_places_searched() {
    let theme = theme();
    let missing_dir = PathBuf::from("/nonexistent/puzzle/fonts");
    let families = [
        "Inter".to_string(),
        "Noto Serif CJK JP".to_string(),
        "Other".to_string(),
    ];
    let errors = FontSet::load_isolated(&theme, std::slice::from_ref(&missing_dir), &families)
        .err()
        .unwrap();
    assert_eq!(errors.len(), 2);
    let first = errors.iter().next().unwrap();
    assert_eq!(first.code, codes::E_FONT_MISSING);
    assert_eq!(first.message, "font family \"Noto Serif CJK JP\" not found");
    let hint = first.hint.as_deref().unwrap();
    assert!(hint.contains("theme fonts (7 files)"), "{hint}");
    assert!(
        hint.contains("/nonexistent/puzzle/fonts (not found)"),
        "{hint}"
    );
    assert!(!hint.contains("system"), "{hint}");
    assert!(first.span.is_none());
}

#[test]
fn a_directory_of_fonts_adds_to_the_bundled_ones() {
    let theme = theme();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("puzzle-pdf-fontdir");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = manifest.join("../../themes/_shared/fonts/IntelOneMono/IntelOneMono-Regular.otf");
    // The same file again under another name: one more face, same family.
    std::fs::copy(&source, dir.join("copy.otf")).unwrap();
    let bundled = FontSet::load_isolated(&theme, &[], &[]).unwrap().faces();
    let set = FontSet::load_isolated(&theme, &[dir], &common::bundled_families()).unwrap();
    assert_eq!(set.faces(), bundled + 1);
}
