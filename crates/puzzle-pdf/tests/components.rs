//! The component styles (alerts, code blocks, tables) in every design (the headings, captions,
//! quotes and lists are in `styles.rs`): each style compiles in
//! each of them without a warning, one style changes only its own component, and long alerts and
//! long code blocks flow across pages in every style. Only the bundled fonts are used.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]
mod common;

use std::path::Path;

use common::{Scratch, TS};
use puzzle_pdf::{FontSet, Pdf, PdfJob};
use puzzle_theme::{
    AlertStyle, CodeStyle, ComponentStyles, FontFamilies, Roots, TableStyle, TemplateInputs, Theme,
    builtin_ids,
};

const ALERTS: &str = r#"= Chapter

#alert(kind: "note")[A note.]
#alert(kind: "tip", title: "Own title")[A tip.]
#alert(kind: "important")[Something important.]
#alert(kind: "warning")[A warning.]
#alert(kind: "caution")[A caution.]
"#;

const CODE: &str = "= Chapter\n\n```rust\n// a comment\nfn main() {\n    let s = \"text\"; let n = 42;\n}\n```\n\n```\nno language\n```\n";

const TABLES: &str = r"= Chapter

#table-block(compact: false, keep: false, landscape: false)[
#table(
  columns: (30%, 70%),
  table.header([Name], [Meaning],),
  table.hline(),
  [`opcode`], [The operation.],
  [`flags`], [Bit flags.],
  [x], [y],
)
]
#table-block(compact: true, keep: true, landscape: false)[
#table(columns: (1fr, 1fr), table.header([A], [B],), table.hline(), [1], [2],)
]
";

fn theme(id: &str) -> Theme {
    puzzle_theme::resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap()
}

fn render(theme: &Theme, styles: ComponentStyles, name: &str, body: &str) -> Pdf {
    let mut inputs = TemplateInputs::from_theme(theme, "Spec");
    inputs.fonts = FontFamilies {
        body: vec!["Intel One Mono".into()],
        heading: vec!["Intel One Mono".into()],
        mono: vec!["Intel One Mono".into()],
    };
    inputs.components = styles;
    let fonts = FontSet::load_isolated(theme, &[], &[]).unwrap();
    let scratch = Scratch::new(name);
    let (target, generated, workspace) = scratch.roots();
    let job = PdfJob {
        body,
        inputs: &inputs,
        theme,
        fonts: &fonts,
        roots: Roots {
            target: &target,
            generated: &generated,
            workspace: &workspace,
        },
        standard: None,
        timestamp: Some(TS),
    };
    puzzle_pdf::render(&job).unwrap_or_else(|e| {
        panic!(
            "{name}: {:?}",
            e.iter().map(|d| &d.message).collect::<Vec<_>>()
        )
    })
}

fn assert_clean(pdf: &Pdf, what: &str) {
    assert!(
        pdf.warnings.is_empty(),
        "{what}: {:?}",
        pdf.warnings.iter().map(|d| &d.message).collect::<Vec<_>>()
    );
}

#[test]
fn every_style_compiles_in_every_design_without_warnings() {
    let body = format!("{ALERTS}\n{CODE}\n{TABLES}");
    for id in builtin_ids() {
        let theme = theme(id);
        let base = theme.component_defaults();
        for alert in AlertStyle::ALL {
            let styles = ComponentStyles {
                alert: *alert,
                ..base
            };
            let what = format!("{id} alert {}", alert.name());
            assert_clean(
                &render(&theme, styles, &format!("c-{id}-a-{}", alert.name()), &body),
                &what,
            );
        }
        for code in CodeStyle::ALL {
            // Numbers and the language label go with every style.
            for (numbers, label) in [(false, false), (true, true)] {
                let mut styles = ComponentStyles {
                    code: *code,
                    language_label: label,
                    ..base
                };
                styles.line_numbers.pdf = numbers;
                let what = format!("{id} code {} numbers {numbers} label {label}", code.name());
                assert_clean(
                    &render(
                        &theme,
                        styles,
                        &format!("c-{id}-c-{}-{numbers}", code.name()),
                        &body,
                    ),
                    &what,
                );
            }
        }
        for table in TableStyle::ALL {
            let styles = ComponentStyles {
                table: *table,
                ..base
            };
            let what = format!("{id} table {}", table.name());
            assert_clean(
                &render(&theme, styles, &format!("c-{id}-t-{}", table.name()), &body),
                &what,
            );
        }
    }
}

#[test]
fn a_style_changes_only_its_own_component() {
    let theme = theme("blueprint");
    let base = theme.component_defaults();
    let other_alert = ComponentStyles {
        alert: AlertStyle::Card,
        ..base
    };
    let other_code = ComponentStyles {
        code: CodeStyle::Dark,
        ..base
    };
    let other_table = ComponentStyles {
        table: TableStyle::Band,
        ..base
    };

    let code_and_tables = format!("{CODE}\n{TABLES}");
    let plain = render(&theme, base, "o-a0", &code_and_tables);
    assert_eq!(
        plain.bytes,
        render(&theme, other_alert, "o-a1", &code_and_tables).bytes
    );

    let alerts_and_tables = format!("{ALERTS}\n{TABLES}");
    let plain = render(&theme, base, "o-c0", &alerts_and_tables);
    assert_eq!(
        plain.bytes,
        render(&theme, other_code, "o-c1", &alerts_and_tables).bytes
    );

    let alerts_and_code = format!("{ALERTS}\n{CODE}");
    let plain = render(&theme, base, "o-t0", &alerts_and_code);
    assert_eq!(
        plain.bytes,
        render(&theme, other_table, "o-t1", &alerts_and_code).bytes
    );

    // And the style does show where its component is.
    let with_alerts = render(&theme, base, "o-s0", ALERTS);
    assert_ne!(
        with_alerts.bytes,
        render(&theme, other_alert, "o-s1", ALERTS).bytes
    );
}

/// `n` one-line paragraphs, each its own paragraph.
fn paragraphs(n: usize) -> String {
    (0..n)
        .map(|i| format!("Paragraph number {i} of the long text."))
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[test]
fn long_alerts_flow_across_pages_in_every_style() {
    let theme = theme("blueprint");
    let base = theme.component_defaults();
    let text = paragraphs(120);
    let plain = render(&theme, base, "f-plain", &format!("= Chapter\n\n{text}\n"));
    for alert in AlertStyle::ALL {
        let styles = ComponentStyles {
            alert: *alert,
            ..base
        };
        let body = format!("= Chapter\n\n#alert(kind: \"warning\")[\n{text}\n]\n");
        let pdf = render(&theme, styles, &format!("f-{}", alert.name()), &body);
        assert_clean(&pdf, alert.name());
        // A block that could not break would be cut off at the page end, and the pages that
        // hold the rest of the text would be missing.
        assert!(
            pdf.pages >= plain.pages,
            "{}: {} pages, the same text without the alert takes {}",
            alert.name(),
            pdf.pages,
            plain.pages
        );
    }
}

#[test]
fn long_code_blocks_break_across_pages_in_every_style() {
    let theme = theme("blueprint");
    let base = theme.component_defaults();
    let lines = (0..260)
        .map(|i| format!("let value_{i} = {i}; // line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = format!("= Chapter\n\n```rust\n{lines}\n```\n");
    let reference = render(&theme, base, "k-ref", &body);
    assert!(reference.pages >= 4, "{}", reference.pages);
    for code in CodeStyle::ALL {
        let styles = ComponentStyles {
            code: *code,
            ..base
        };
        let pdf = render(&theme, styles, &format!("k-{}", code.name()), &body);
        assert_clean(&pdf, code.name());
        assert!(
            pdf.pages >= reference.pages,
            "{}: {} pages",
            code.name(),
            pdf.pages
        );
    }
}

#[test]
fn main_typ_names_the_styles_and_only_the_dark_style_brings_colours() {
    let theme = theme("blueprint");
    let base = theme.component_defaults();
    let main = render(&theme, base, "m-0", ALERTS).main;
    assert!(
        main.contains(
            "components: (alert: \"bar\", code: (style: \"box\", line-numbers: true, language-label: false), table: \"rule\", heading: (style: \"rule\", chapter-break: true), caption: (style: \"label\", position: \"below\"), quote: \"native\", list: \"native\")"
        ),
        "main.typ lacks the default components"
    );
    let dark = render(
        &theme,
        ComponentStyles {
            code: CodeStyle::Dark,
            ..base
        },
        "m-1",
        ALERTS,
    )
    .main;
    assert!(
        dark.contains("dark: (ground: rgb("),
        "main.typ lacks the dark colours"
    );
    assert!(!main.contains("dark:"));
}

#[test]
fn wrapped_and_unbreakable_code_lines_compile_in_every_style_with_and_without_numbers() {
    // A line with spaces that wraps, a 200-character token with no break point, and an empty
    // line. The layout (number column | code column, long tokens cut with zero-width breaks)
    // must compile cleanly and take the same pages whether or not the lines are numbered.
    let words = (0..60)
        .map(|i| format!("word{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let token = "A".repeat(200);
    let body =
        format!("= Chapter\n\n```c\nint a = 1;\n\n/* {words} */\nchar *s = \"{token}\";\n```\n");
    for id in builtin_ids() {
        let theme = theme(id);
        let base = theme.component_defaults();
        for code in CodeStyle::ALL {
            let mut pages = Vec::new();
            for numbers in [false, true] {
                let mut styles = ComponentStyles {
                    code: *code,
                    ..base
                };
                styles.line_numbers.pdf = numbers;
                let name = format!("w-{id}-{}-{numbers}", code.name());
                let pdf = render(&theme, styles, &name, &body);
                assert_clean(&pdf, &name);
                pages.push(pdf.pages);
            }
            assert_eq!(pages[0], pages[1], "{id} {}", code.name());
        }
    }
}
