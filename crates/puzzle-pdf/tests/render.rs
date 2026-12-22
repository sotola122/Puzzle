#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]
mod common;

use common::*;
use puzzle_diag::{Severity, codes};
use puzzle_pdf::PdfStandard;

#[test]
fn compiles_a_tiny_body_with_the_bundled_theme() {
    let scratch = Scratch::new("tiny");
    let pdf =
        render(&scratch, BODY).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
    assert!(pdf.bytes.starts_with(b"%PDF-"));
    assert!(pdf.pages >= 2, "cover and body: {} pages", pdf.pages);
    assert!(
        pdf.main
            .starts_with("#import \"/theme/typst/template.typ\"")
    );
    assert!(pdf.main.ends_with(BODY));
    assert!(
        pdf.warnings.is_empty(),
        "{:?}",
        pdf.warnings.iter().collect::<Vec<_>>()
    );
    assert!(find(&pdf.bytes, "/Outlines"), "headings become bookmarks");
}

#[test]
fn same_input_and_timestamp_give_the_same_bytes() {
    let scratch = Scratch::new("repro");
    let first = render(&scratch, BODY).unwrap();
    let second = render(&scratch, BODY).unwrap();
    assert_eq!(first.bytes, second.bytes);

    let parallel: Vec<Vec<u8>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|_| s.spawn(|| render(&scratch, BODY).unwrap().bytes))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(parallel.iter().all(|b| *b == first.bytes));

    let later = render_with(
        &scratch,
        BODY,
        Options {
            standard: None,
            timestamp: Some(TS + 1),
            inputs: None,
        },
    )
    .unwrap();
    assert_ne!(first.bytes, later.bytes);
}

#[test]
fn a_missing_timestamp_still_records_a_creation_date() {
    let scratch = Scratch::new("now");
    let pdf = render_with(
        &scratch,
        BODY,
        Options {
            standard: None,
            timestamp: None,
            inputs: None,
        },
    )
    .unwrap();
    assert!(find(&pdf.bytes, "CreateDate"));
}

#[test]
fn pdf_a_standards_are_marked_in_the_xmp_metadata() {
    let scratch = Scratch::new("pdfa");
    // The contents heading is Japanese, and PDF/A refuses glyphs a font lacks: leave it out.
    let mut i = inputs("PDF/A");
    i.toc_depth = 0;
    let options = |standard| Options {
        standard,
        timestamp: Some(TS),
        inputs: Some(&i),
    };
    let plain = render_with(&scratch, BODY, options(None)).unwrap();
    assert!(!find(&plain.bytes, "pdfaid"));
    for (standard, part) in [(PdfStandard::A2b, "2"), (PdfStandard::A3b, "3")] {
        let pdf = render_with(&scratch, BODY, options(Some(standard)))
            .unwrap_or_else(|e| panic!("{standard:?}: {:?}", e.iter().collect::<Vec<_>>()));
        assert!(
            find(&pdf.bytes, &format!("pdfaid:part>{part}<")),
            "{standard:?}"
        );
        assert!(find(&pdf.bytes, "pdfaid:conformance>B<"));
    }
}

#[test]
fn svg_without_size_is_placed_at_one_pixel_is_three_quarters_of_a_point() {
    let scratch = Scratch::new("svgsize");
    scratch.write("gen/a.svg", &svg(400, 200));
    let body = "= Chapter\n\n#context {\n  let m = measure(image(\"/gen/a.svg\"))\n  assert(calc.abs(m.width - 300pt) < 0.01pt)\n  assert(calc.abs(m.height - 150pt) < 0.01pt)\n}\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn images_are_read_from_the_three_roots() {
    let scratch = Scratch::new("roots");
    scratch.write("gen/g.svg", &svg(40, 20));
    scratch.write("target/t.svg", &svg(40, 20));
    scratch.write("workspace/w.svg", &svg(40, 20));
    let body = "= Chapter\n\n#image(\"/gen/g.svg\", alt: \"g\")\n#image(\"/target/t.svg\", alt: \"t\")\n#image(\"/workspace/w.svg\", alt: \"w\")\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn every_cover_theme_compiles() {
    let scratch = Scratch::new("covers");
    for name in ENV.theme.cover_themes() {
        let mut i = inputs("Cover Test");
        i.cover_theme = name.clone();
        i.stamps = vec!["A".into(), "B".into()];
        let pdf = render_with(
            &scratch,
            BODY,
            Options {
                standard: None,
                timestamp: Some(TS),
                inputs: Some(&i),
            },
        )
        .unwrap_or_else(|e| panic!("{name}: {:?}", e.iter().collect::<Vec<_>>()));
        assert!(pdf.pages >= 2, "{name}");
    }
}

#[test]
fn a_fully_filled_input_compiles() {
    let scratch = Scratch::new("full");
    scratch.write("workspace/config/assets/logo.svg", &svg(80, 30));
    let mut i = inputs("Spec \"A\"");
    i.doc_id = Some("DOC-1".into());
    i.version = Some("v1.0".into());
    i.date = Some("2026-12-06".into());
    i.author = Some("Author".into());
    i.company = Some("Example Co.".into());
    i.department = Some("R&D".into());
    i.copyright_year = Some(2026);
    i.logo = Some("config/assets/logo.svg".into());
    i.confidential = Some("Confidential".into());
    i.watermark = Some("Draft".into());
    i.cover_seed = -3;
    i.cover_ratio = (3.5, 1.0);
    i.stamps = vec!["Approve".into()];
    i.revisions = vec![puzzle_theme::Revision {
        version: "1.0.0".into(),
        date: "2026-12-06".into(),
        note: "line 1\nline 2 \"q\" # $".into(),
        author: Some("A \"q\"".into()),
    }];
    i.toc_depth = 0;
    i.number_depth = 2;
    let pdf = render_with(
        &scratch,
        "= Chapter\n\n== A\n\n=== B\n\n==== C\n",
        Options {
            standard: None,
            timestamp: Some(TS),
            inputs: Some(&i),
        },
    )
    .unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
    assert!(
        pdf.main.contains(
            "revisions: ((\"1.0.0\", \"2026-12-06\", \"line 1\\nline 2 \\\"q\\\" # $\", \"A \\\"q\\\"\"),),"
        )
    );
    assert!(pdf.main.contains("cover-ratio: (3.5, 1),"));
    assert!(pdf.main.contains("cover-seed: -3,"));
    assert!(pdf.main.contains("stamps: (\"Approve\",),"));
}

#[test]
fn alert_and_table_block_are_available_to_the_body() {
    let scratch = Scratch::new("blocks");
    let body = "= Chapter\n\n#alert(kind: \"warning\", title: \"Careful\")[Text]\n#alert(kind: \"note\")[Text]\n#alert(kind: \"tip\")[Text]\n#alert(kind: \"important\", title: \"Custom\")[Text]\n#alert(kind: \"caution\")[Text]\n#table-block(compact: true, keep: true)[#table(columns: 2, [a], [b])]\n#table-block(landscape: true)[#table(columns: 2, [a], [b])]\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

/// Typst source asserting that the page of the `<{from}>` marker is `{relation}` that of `<{to}>`.
fn page_check(from: &str, to: &str, relation: &str) -> String {
    format!(
        "#context assert(query(<{from}>).first().location().page() {relation} query(<{to}>).first().location().page())\n"
    )
}

#[test]
fn an_alert_longer_than_a_page_flows_across_pages() {
    let scratch = Scratch::new("longalert");
    let paragraphs = "Paragraph of a long alert that keeps going, with enough words to fill a few lines of the page.\n\n".repeat(40);
    let body = format!(
        "= Chapter\n\n#alert(kind: \"warning\", title: \"Long\")[#metadata(none) <first>\n\n{paragraphs}#metadata(none) <last>]\n\n{}",
        page_check("first", "last", "<"),
    );
    let pdf =
        render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
    assert!(
        pdf.pages >= 4,
        "cover and a body of more than two pages: {} pages",
        pdf.pages
    );
}

#[test]
fn a_short_alert_is_not_split_between_pages() {
    let scratch = Scratch::new("shortalert");
    // 205 mm of filler leave too little room on the page for the alert's six lines.
    let body = format!(
        "= Chapter\n\n#v(205mm)\n\n#alert(kind: \"note\")[#metadata(none) <first>\n\nOne.\n\nTwo.\n\nThree.\n\nFour.\n\nFive.\n\n#metadata(none) <last>]\n\n{}",
        page_check("first", "last", "=="),
    );
    render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

/// Heights of one-column tables 24 mm wide holding `texts`, compared with a one-line cell.
/// A token that cannot break stays on one line and spills out of the cell; one that can break wraps.
fn narrow_cell_body(texts: &[&str]) -> String {
    let cells = texts
        .iter()
        .map(|t| format!("measure(table(columns: (24mm,), stroke: none, [{t}])).height"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "= Chapter\n\n#context {{\n  let one = measure(table(columns: (24mm,), stroke: none, [ab])).height\n  for h in ({cells}) {{ assert(h > one + 6pt, message: \"the token did not wrap: \" + repr(h)) }}\n}}\n"
    )
}

#[test]
fn long_tokens_in_narrow_table_cells_wrap_instead_of_spilling() {
    let scratch = Scratch::new("cellwrap");
    let body = narrow_cell_body(&[
        "MODE=0x10/0x20/0x30/0x40",
        "radio_tx_queue_status_flag_ready",
        "SPEC-RADIO-017/021-SPEC-LOG-008",
        "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6",
    ]);
    render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn words_under_twenty_letters_are_not_split() {
    let scratch = Scratch::new("cellkeep");
    let body = "= Chapter\n\n#context {\n  let one = measure(table(columns: (60mm,), stroke: none, [ab])).height\n  assert(measure(table(columns: (60mm,), stroke: none, [Characteristic])).height < one + 1pt)\n}\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

/// Asserts, inside Typst, that each `raw` body wraps in a 24 mm column (a line break was taken
/// inside the identifier) or, with `wraps = false`, stays on one line.
fn narrow_code_body(codes: &[&str], wraps: bool) -> String {
    let heights = codes
        .iter()
        .map(|c| {
            format!(
                "measure(block(width: 24mm, {{ set par(justify: false); raw(\"{c}\") }})).height"
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let check = if wraps {
        "h > one + 6pt"
    } else {
        "h < one + 1pt"
    };
    format!(
        "= Chapter\n\n#context {{\n  let one = measure(block(width: 24mm, {{ set par(justify: false); raw(\"ab\") }})).height\n  for h in ({heights}) {{ assert({check}, message: \"unexpected height: \" + repr(h) + \" vs \" + repr(one)) }}\n}}\n"
    )
}

#[test]
fn inline_code_breaks_after_delimiters_and_at_camel_case_humps() {
    let scratch = Scratch::new("codewrap");
    let body = narrow_code_body(
        &[
            "radio_tx_queue_status_flag_ready",
            "gateway.session.retry_limit.value",
            "/var/lib/node/state_cache/index.json",
            "node::power::sleep_controller",
            "error-recovery-handler-chain",
            "FirmwareUpdateSessionManager",
        ],
        true,
    );
    render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn inline_code_has_no_break_before_a_leading_delimiter_or_inside_a_word() {
    let scratch = Scratch::new("codekeep");
    let body = narrow_code_body(&["--verbose", "__init__", "_x", "Characteristic"], false);
    render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn broken_inline_code_stays_whole_in_the_text_layer() {
    let scratch = Scratch::new("codetext");
    let identifier = "radio_tx_queue_status_flag_ready";
    let body = format!("= Chapter\n\n#block(width: 24mm, raw(\"{identifier}\"))\n");
    let pdf =
        render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
    let document = pdf_oxide::PdfDocument::from_bytes(pdf.bytes).unwrap();
    let mut text = String::new();
    for page in 0..document.page_count().unwrap() {
        text.push_str(&document.extract_text(page).unwrap());
    }
    assert!(!text.contains('\u{200B}'), "zero-width space in {text:?}");
    let flat: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(flat.contains(identifier), "identifier split in {text:?}");
    assert!(
        !text.contains(identifier),
        "the identifier was not wrapped in {text:?}"
    );
}

#[test]
fn a_long_code_block_continues_on_the_next_page_instead_of_being_cut_off() {
    let scratch = Scratch::new("codebreak");
    let lines = (1..=120)
        .map(|n| format!("step_{n}()"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = format!("= Chapter\n\n```\n{lines}\n```\n");
    let pdf =
        render(&scratch, &body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
    let document = pdf_oxide::PdfDocument::from_bytes(pdf.bytes).unwrap();
    let mut text = String::new();
    for page in 0..document.page_count().unwrap() {
        text.push_str(&document.extract_text(page).unwrap());
    }
    assert!(
        text.contains("step_120()"),
        "the end of the block was cut off"
    );
}

#[test]
fn katakana_words_of_up_to_six_characters_are_not_split_in_table_cells() {
    let scratch = Scratch::new("kana");
    let body = "= Chapter\n\n#context {\n  let one = measure(table(columns: (12mm,), stroke: none, [ab])).height\n  assert(measure(table(columns: (12mm,), stroke: none, [ターゲット])).height < one + 1pt, message: \"a short katakana word was split\")\n  assert(measure(table(columns: (12mm,), stroke: none, [アイウエオカキクケ])).height > one + 6pt, message: \"a long katakana word did not wrap\")\n}\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

#[test]
fn inline_code_in_a_table_cell_is_95_percent_of_the_cell_text() {
    // Ten characters of the monospaced face (0.614 em) at 0.95 × 9 pt, as the width
    // model of puzzle-doc assumes. In body text the factor is 0.89 of 10.5 pt.
    let scratch = Scratch::new("codesize");
    let body = "= Chapter\n\n#context {\n  let cell = measure(table(columns: 1, stroke: none, inset: 0pt, [`abcdefghij`])).width\n  assert(calc.abs(cell - 10 * 0.614 * 9pt * 0.95) < 0.6pt, message: \"cell code is \" + repr(cell))\n  let body = measure(`abcdefghij`).width\n  assert(calc.abs(body - 10 * 0.614 * 10.5pt * 0.89) < 0.6pt, message: \"body code is \" + repr(body))\n}\n";
    render(&scratch, body).unwrap_or_else(|e| panic!("{:?}", e.iter().collect::<Vec<_>>()));
}

fn first_error(scratch: &Scratch, body: &str) -> puzzle_diag::Diagnostic {
    let errors = render(scratch, body).unwrap_err();
    assert!(errors.has_errors());
    errors.iter().next().unwrap().clone()
}

#[test]
fn compile_errors_carry_the_position_in_main_typ() {
    let scratch = Scratch::new("diag-main");
    let main_lines = {
        let pdf = render(&scratch, "= C\n").unwrap();
        pdf.main.lines().count() as u32
    };
    // The body starts on the line after the blank line that follows the template call.
    let d = first_error(&scratch, "#nofunc(1)\n");
    assert_eq!(d.code, codes::E_PDF_COMPILE);
    assert_eq!(d.severity, Severity::Error);
    let span = d.span.unwrap();
    assert_eq!(span.file, std::path::PathBuf::from("main.typ"));
    assert_eq!(span.line, main_lines);
    assert_eq!(span.column, 2);
    assert!(d.message.contains("unknown variable"));

    let d = first_error(&scratch, "#let x = (1,\n");
    assert_eq!(d.span.unwrap().file, std::path::PathBuf::from("main.typ"));
}

#[test]
fn missing_images_and_paths_outside_the_roots_are_not_found() {
    let scratch = Scratch::new("diag-files");
    for src in [
        "/gen/missing.svg",
        "/workspace/../etc/passwd",
        "/other/x.svg",
        "/theme/theme.toml",
        "/theme/fonts/Inter-Regular.ttf",
    ] {
        let d = first_error(&scratch, &format!("#image(\"{src}\", alt: \"x\")\n"));
        assert!(d.message.contains("file not found"), "{src}: {}", d.message);
        assert_eq!(d.span.unwrap().file, std::path::PathBuf::from("main.typ"));
    }
}

#[test]
fn errors_inside_the_theme_name_the_theme_file() {
    let scratch = Scratch::new("diag-theme");
    let d = first_error(&scratch, "#alert(kind: \"bogus\")[x]\n");
    let span = d.span.unwrap();
    // The alert is drawn by the shared component, which the design mounts.
    assert_eq!(
        span.file,
        std::path::PathBuf::from("@puzzle/blueprint").join("typst/components/alert.typ")
    );
}

#[test]
fn typst_warnings_do_not_fail_the_build() {
    let scratch = Scratch::new("diag-warn");
    let pdf = render(&scratch, "= C\n\n#text(font: \"Does Not Exist\")[x]\n").unwrap();
    let warning = pdf.warnings.iter().next().expect("a warning");
    assert_eq!(warning.code, codes::W_PDF_COMPILE);
    assert_eq!(warning.severity, Severity::Warning);
    assert!(warning.span.is_some());
}

#[test]
fn a_missing_logo_is_reported_before_compiling() {
    let scratch = Scratch::new("logo");
    let mut i = inputs("T");
    i.logo = Some("config/assets/none.svg".into());
    let errors = render_with(
        &scratch,
        BODY,
        Options {
            standard: None,
            timestamp: Some(TS),
            inputs: Some(&i),
        },
    )
    .unwrap_err();
    let d = errors.iter().next().unwrap();
    assert_eq!(d.code, codes::E_PDF_COMPILE);
    assert!(d.message.starts_with("logo not found: "));
    assert!(d.span.is_none());
}

#[test]
fn unknown_cover_theme_stops_before_compiling() {
    let scratch = Scratch::new("cover");
    let mut i = inputs("T");
    i.cover_theme = "nope".into();
    let errors = render_with(
        &scratch,
        BODY,
        Options {
            standard: None,
            timestamp: Some(TS),
            inputs: Some(&i),
        },
    )
    .unwrap_err();
    assert_eq!(errors.iter().next().unwrap().code, codes::E_COVER_UNKNOWN);
}

#[test]
fn input_fonts_missing_from_the_font_set_are_reported() {
    let scratch = Scratch::new("fonts");
    // The isolated set has only the bundled fonts.
    let mut i = puzzle_theme::TemplateInputs::from_theme(&ENV.theme, "T");
    i.fonts.body = vec!["Inter".into(), "Noto Serif CJK JP".into()];
    i.fonts.mono = vec!["Intel One Mono".into(), "Other Mono".into()];
    let errors = render_with(
        &scratch,
        BODY,
        Options {
            standard: None,
            timestamp: Some(TS),
            inputs: Some(&i),
        },
    )
    .unwrap_err();
    let names: Vec<_> = errors.iter().map(|d| d.message.clone()).collect();
    assert_eq!(errors.len(), 2, "{names:?}");
    assert!(errors.iter().all(|d| d.code == codes::E_FONT_MISSING));
    assert!(names[0].contains("Noto Serif CJK JP"));
    assert!(names[1].contains("Other Mono"));
}
