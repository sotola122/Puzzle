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
use puzzle_theme::{
    FontFamilies, Revision, Roots, TemplateInputs, Theme, builtin_ids, color_theme_ids,
    resolve_colors,
};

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
    i.features = vec![
        "BLE 5.0".into(),
        "8 MiB flash".into(),
        "CRC-16".into(),
        "OTA update with a spare slot".into(),
        "Temperature and humidity".into(),
    ];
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
        assert!(pdf.pages >= 3, "{id}: {} pages", pdf.pages);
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

/// The literal colours of a composed `main.typ`, replaced by a marker.
fn without_colours(main: &str) -> String {
    let mut out = String::new();
    let mut rest = main;
    while let Some(at) = rest.find("rgb(\"#") {
        out.push_str(&rest[..at]);
        out.push_str("rgb(COLOUR)");
        let end = rest[at..].find("\")").map_or(rest.len(), |e| at + e + 2);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[test]
fn every_design_compiles_with_the_mono_palette_and_with_another_without_warnings() {
    for id in builtin_ids() {
        let theme = theme(id);
        for palette in ["mono", "burgundy"] {
            let scratch = scratch(&format!("themes-colors-{id}-{palette}"));
            let mut i = filled(&theme);
            i.apply_colors(&resolve_colors(palette).unwrap());
            let pdf = render(&theme, &scratch, &i, BODY);
            assert!(
                pdf.warnings.is_empty(),
                "{id} {palette}: {:?}",
                pdf.warnings.iter().map(|d| &d.message).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn every_palette_compiles_in_every_design() {
    for id in builtin_ids() {
        let theme = theme(id);
        for palette in color_theme_ids() {
            let scratch = scratch(&format!("themes-all-{id}-{palette}"));
            let mut i = filled(&theme);
            i.apply_colors(&resolve_colors(palette).unwrap());
            i.toc_depth = 2;
            render(
                &theme,
                &scratch,
                &i,
                "= Chapter\n\n#alert(kind: \"warning\")[A warning.]\n",
            );
        }
    }
}

#[test]
fn the_colour_theme_changes_the_colours_and_nothing_else() {
    for id in builtin_ids() {
        let theme = theme(id);
        let scratch = scratch(&format!("themes-swap-{id}"));
        let make = |palette: &str| {
            let mut i = filled(&theme);
            i.apply_colors(&resolve_colors(palette).unwrap());
            let fonts = FontSet::load_isolated(&theme, &[], &[]).unwrap();
            let (target, generated, workspace) = scratch.roots();
            let job = PdfJob {
                body: BODY,
                inputs: &i,
                theme: &theme,
                fonts: &fonts,
                roots: Roots {
                    target: &target,
                    generated: &generated,
                    workspace: &workspace,
                },
                standard: None,
                timestamp: Some(TS),
            };
            puzzle_pdf::render(&job).unwrap()
        };
        let blue = make("blue");
        let teal = make("teal");
        // The document is the same but for its colours: the same text, the same layout.
        assert_eq!(
            without_colours(&blue.main),
            without_colours(&teal.main),
            "{id}"
        );
        assert_ne!(blue.main, teal.main, "{id}");
        assert_eq!(blue.pages, teal.pages, "{id}");
        assert_ne!(blue.bytes, teal.bytes, "{id}");
    }
}

#[test]
fn a_profile_accent_replaces_the_palettes_accent_in_the_template_call() {
    let theme = theme("datasheet");
    let mut i = filled(&theme);
    i.apply_colors(&resolve_colors("teal").unwrap());
    i.accent = puzzle_theme::Rgb(0x11, 0x22, 0x33);
    let main = puzzle_pdf::compose(&PdfJob {
        body: "",
        inputs: &i,
        theme: &theme,
        fonts: &FontSet::load_isolated(&theme, &[], &[]).unwrap(),
        roots: Roots {
            target: Path::new("."),
            generated: Path::new("."),
            workspace: Path::new("."),
        },
        standard: None,
        timestamp: None,
    });
    assert!(main.contains("accent: rgb(\"#112233\"),"));
    // The roles dictionary carries the same accent; the other roles are the palette's.
    assert!(main.contains("colors: (ink: rgb(\"#1b2528\"), "));
    assert!(main.contains("accent: rgb(\"#112233\"), accent2:"));
}

#[test]
fn the_highlight_theme_of_the_pdf_is_made_from_the_documents_palette() {
    // The template reads `/theme/highlight.tmTheme` for `raw`. The body asserts, in Typst, that
    // the file holds the palette's keyword colour and not another palette's.
    for id in builtin_ids() {
        let theme = theme(id);
        for (palette, other) in [("mono", "burgundy"), ("burgundy", "teal")] {
            let scratch = scratch(&format!("themes-highlight-{id}-{palette}"));
            let mut i = filled(&theme);
            let roles = resolve_colors(palette).unwrap();
            i.apply_colors(&roles);
            let keyword = roles.roles.syntax.keyword;
            let not = resolve_colors(other).unwrap().roles.syntax.keyword;
            let body = format!(
                "= Chapter\n\n#let t = read(\"/theme/highlight.tmTheme\")\n#assert(t.contains(\"<string>{keyword}</string>\"))\n#assert(not t.contains(\"<string>{not}</string>\"))\n```rust\nfn main() {{}}\n```\n"
            );
            render(&theme, &scratch, &i, &body);
        }
    }
}

#[test]
fn a_palette_recolours_code_in_the_pdf_and_nothing_else_of_the_layout() {
    let theme = theme("datasheet");
    let scratch = scratch("themes-code-colours");
    let body = "= Chapter\n\n```rust\nfn main() { let x = 1 + 2; } // done\n```\n";
    let make = |palette: &str| {
        let mut i = filled(&theme);
        i.apply_colors(&resolve_colors(palette).unwrap());
        // The UI roles are the same in both: only the syntax roles differ.
        let mut base = resolve_colors("blue").unwrap().roles;
        base.syntax = resolve_colors(palette).unwrap().roles.syntax;
        i.colors = base;
        i.accent = base.accent;
        i.accent2 = base.accent2;
        i.confidential_color = base.mark;
        render(&theme, &scratch, &i, body)
    };
    let a = make("blue");
    let b = make("burgundy");
    // Same layout, same text; the PDF differs, and the template call differs in no colour.
    assert_eq!(a.pages, b.pages);
    assert_eq!(a.main, b.main);
    assert_ne!(a.bytes, b.bytes);
}
