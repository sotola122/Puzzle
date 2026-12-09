//! Every bundled theme compiles the same inputs and the same body: the template functions the
//! body may call (`alert`, `table-block`, figures, code, footnotes), the optional inputs both
//! present and absent, and every cover theme the theme lists. Only the bundled fonts are used,
//! so the result does not depend on the host.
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

use common::{Scratch, TS, svg};
use puzzle_pdf::{FontSet, Pdf, PdfJob};
use puzzle_theme::{FontFamilies, Revision, Roots, TemplateInputs, Theme, builtin_ids};

/// Markup of the kinds the Markdown writer produces.
const BODY: &str = r#"= First chapter

Body text with a footnote.#footnote[A note.] And `inline_code_with_a_long_identifier` in it.

== Section

=== Subsection

==== Fourth level

===== Fifth level

- one
- two

+ first
+ second

#alert(kind: "note")[A note.]
#alert(kind: "tip", title: "Own title")[A tip.]
#alert(kind: "important")[Something important.]
#alert(kind: "warning")[A warning.]
#alert(kind: "caution")[A caution.]

#table-block(compact: false, keep: false, landscape: false)[
#table(
  columns: (30%, 70%),
  table.header([Name], [Meaning],),
  table.hline(),
  [`opcode`], [The operation.],
  [`flags`], [Bit flags: MODE=0x10/0x20 and radio_tx_queue_depth_limit.],
)
]

#table-block(compact: true, keep: true, landscape: false)[
#table(
  columns: (1fr, 1fr),
  table.header([A], [B],),
  table.hline(),
  [1], [2],
)
]

#table-block(compact: false, keep: false, landscape: true)[
#table(
  columns: (1fr, 1fr),
  table.header([A], [B],),
  table.hline(),
  [wide], [table],
)
]

#figure(
  image("/gen/a.svg", alt: "A figure"),
  kind: image,
  caption: [A figure],
)

```c
int main(void) {
    return 0;
}
```

= Second chapter

#figure(
  image("/gen/a.svg"),
  kind: image,
  caption: [],
)
"#;

fn theme(id: &str) -> Theme {
    puzzle_theme::resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap()
}

/// The one family every bundled theme bundles; the formal theme's own families are system fonts.
fn bundled_fonts() -> FontFamilies {
    FontFamilies {
        body: vec!["Intel One Mono".into()],
        heading: vec!["Intel One Mono".into()],
        mono: vec!["Intel One Mono".into()],
    }
}

fn render(theme: &Theme, scratch: &Scratch, inputs: &TemplateInputs, body: &str) -> Pdf {
    let fonts = FontSet::load_isolated(theme, &[], &[]).unwrap();
    let (target, generated, workspace) = scratch.roots();
    let job = PdfJob {
        body,
        inputs,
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
            "{}: {:?}",
            theme.id(),
            e.iter().map(|d| &d.message).collect::<Vec<_>>()
        )
    })
}

fn filled(theme: &Theme) -> TemplateInputs {
    let mut i = TemplateInputs::from_theme(theme, "Spec \"A\"");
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
    i.stamps = vec!["Write".into(), "Check".into(), "Approve".into()];
    i.revisions = vec![
        Revision {
            version: "1.0".into(),
            date: "2026-12-01".into(),
            note: "First".into(),
            author: Some("A".into()),
        },
        Revision {
            version: "1.1".into(),
            date: "2026-12-06".into(),
            note: "Second \"q\" # $".into(),
            author: None,
        },
    ];
    i.toc_depth = 5;
    i.number_depth = 5;
    i.fonts = bundled_fonts();
    i
}

fn scratch(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    scratch.write("gen/a.svg", &svg(400, 200));
    scratch.write("workspace/config/assets/logo.svg", &svg(80, 30));
    scratch
}

#[test]
fn every_bundled_theme_compiles_a_full_document_without_warnings() {
    for id in builtin_ids() {
        let theme = theme(id);
        let scratch = scratch(&format!("themes-full-{id}"));
        let pdf = render(&theme, &scratch, &filled(&theme), BODY);
        // The plain theme has no cover page.
        assert!(pdf.pages >= 4, "{id}: {} pages", pdf.pages);
        assert!(
            pdf.warnings.is_empty(),
            "{id}: {:?}",
            pdf.warnings.iter().map(|d| &d.message).collect::<Vec<_>>()
        );
        assert!(
            pdf.main
                .starts_with("#import \"/theme/typst/template.typ\""),
            "{id}"
        );
    }
}

#[test]
fn every_bundled_theme_compiles_a_bare_document() {
    for id in builtin_ids() {
        let theme = theme(id);
        let scratch = scratch(&format!("themes-bare-{id}"));
        let mut i = TemplateInputs::from_theme(&theme, "Bare");
        i.fonts = bundled_fonts();
        i.toc_depth = 0;
        i.number_depth = 0;
        let pdf = render(&theme, &scratch, &i, "= Chapter\n\nText.\n");
        assert!(pdf.pages >= 1, "{id}");
        assert!(pdf.warnings.is_empty(), "{id}");
    }
}

#[test]
fn every_cover_theme_of_every_bundled_theme_compiles() {
    for id in builtin_ids() {
        let theme = theme(id);
        for name in theme.cover_themes() {
            let scratch = scratch(&format!("themes-cover-{id}-{name}"));
            let mut i = filled(&theme);
            i.cover_theme.clone_from(name);
            let pdf = render(&theme, &scratch, &i, "= Chapter\n\nText.\n");
            assert!(pdf.pages >= 1, "{id} {name}");
        }
    }
}

#[test]
fn a_theme_changes_the_page() {
    // The same inputs and body make different documents in different themes.
    let mut all = Vec::new();
    for id in builtin_ids() {
        let theme = theme(id);
        let scratch = scratch(&format!("themes-differ-{id}"));
        all.push((id, render(&theme, &scratch, &filled(&theme), BODY).bytes));
    }
    for (i, (a, bytes_a)) in all.iter().enumerate() {
        for (b, bytes_b) in &all[i + 1..] {
            assert_ne!(bytes_a, bytes_b, "{a} and {b}");
        }
    }
}

#[test]
fn the_formal_theme_names_a_missing_japanese_system_font() {
    // Only Intel One Mono is bundled with the formal theme; the serif and sans faces come from
    // the system. Without them the build is an `E_FONT_MISSING`, not a silent substitute.
    let formal = theme("formal");
    let wanted = formal.tokens().fonts.all();
    let err = FontSet::load_isolated(&formal, &[], &wanted).unwrap_err();
    let d = err.iter().next().unwrap();
    assert_eq!(d.code, puzzle_diag::codes::E_FONT_MISSING);
    assert!(d.message.contains("Noto Serif CJK JP"), "{}", d.message);
}
