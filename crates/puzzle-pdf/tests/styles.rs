//! The styles of headings, figure captions, quotes and lists in every design: each compiles in
//! each of them without a warning, one style changes only its own component, and in every heading
//! style the contents show the right pages, the PDF has its bookmarks and a heading is never the
//! last thing on a page. Only the bundled fonts are used.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]
mod common;

use std::fmt::Write as _;
use std::path::Path;

use common::{Scratch, TS, svg};
use puzzle_pdf::{FontSet, Pdf, PdfJob};
use puzzle_theme::{
    CaptionPosition, CaptionStyle, ComponentChoice, ComponentStyles, FontFamilies, HeadingStyle,
    ListStyle, QuoteStyle, Roots, TemplateInputs, Theme, builtin_ids,
};

/// Headings of every level, figures with and without a title, quotes (single, several
/// paragraphs, nested) and lists three levels deep.
const SAMPLE: &str = r#"= Chapter one

== Section one

=== Subsection

==== Item

===== Detail

Text before a figure.

#figure(
  image("/target/a.svg"),
  kind: image,
  caption: [A figure with a title],
)

#figure(
  image("/target/a.svg"),
  kind: image,
  caption: [],
)

#quote(block: true)[
One paragraph quoted.
]

#quote(block: true)[
First paragraph.

Second paragraph.

#quote(block: true)[
Nested.
#quote(block: true)[
Nested twice.
]
]
]

- one
  - two
    - three
      - four
- again

+ first
  + second
    + third
      + fourth
+ again

#block[
#set enum(numbering: "1.", start: 10)
+ ten
+ eleven
]

= Chapter two

== Section two
"#;

fn theme(id: &str) -> Theme {
    puzzle_theme::resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap()
}

/// Renders `body` with the styles and the changes `tweak` makes to the template inputs.
fn render_with(
    theme: &Theme,
    styles: ComponentStyles,
    name: &str,
    body: &str,
    tweak: impl FnOnce(&mut TemplateInputs),
) -> Pdf {
    let mut inputs = TemplateInputs::from_theme(theme, "Spec");
    inputs.fonts = FontFamilies {
        body: vec!["Intel One Mono".into()],
        heading: vec!["Intel One Mono".into()],
        mono: vec!["Intel One Mono".into()],
    };
    inputs.components = styles;
    tweak(&mut inputs);
    let fonts = FontSet::load_isolated(theme, &[], &[]).unwrap();
    let scratch = Scratch::new(name);
    scratch.write("target/a.svg", &svg(300, 100));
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

fn render(theme: &Theme, styles: ComponentStyles, name: &str, body: &str) -> Pdf {
    render_with(theme, styles, name, body, |_| {})
}

fn assert_clean(pdf: &Pdf, what: &str) {
    assert!(
        pdf.warnings.is_empty(),
        "{what}: {:?}",
        pdf.warnings.iter().map(|d| &d.message).collect::<Vec<_>>()
    );
}

#[test]
fn the_defaults_of_a_profile_without_the_keys_are_the_designs_own() {
    for id in builtin_ids() {
        let theme = theme(id);
        let defaults = theme.component_defaults();
        // The template inputs start from the design's defaults, and a choice that names nothing
        // (or only empty names) leaves them alone.
        assert_eq!(
            TemplateInputs::from_theme(&theme, "T").components,
            defaults,
            "{id}"
        );
        assert_eq!(
            theme.components(&ComponentChoice::default()).unwrap(),
            defaults,
            "{id}"
        );
        assert_eq!(
            theme
                .components(&ComponentChoice {
                    heading: Some(""),
                    caption: Some(""),
                    caption_position: Some(""),
                    quote: Some(""),
                    list: Some(""),
                    ..ComponentChoice::default()
                })
                .unwrap(),
            defaults,
            "{id}"
        );
        // And the Typst call names them.
        let main = render(&theme, defaults, &format!("d-{id}"), SAMPLE).main;
        let want = format!(
            "heading: (style: \"{}\", chapter-break: {}), caption: (style: \"label\", position: \"below\"), quote: \"native\", list: \"native\")",
            defaults.heading.name(),
            defaults.chapter_break
        );
        assert!(main.contains(&want), "{id}");
    }
}

#[test]
fn every_style_compiles_in_every_design_without_warnings() {
    for id in builtin_ids() {
        let theme = theme(id);
        let base = theme.component_defaults();
        for heading in HeadingStyle::ALL {
            // A chapter that starts a page, and one that does not.
            for chapter_break in [true, false] {
                let styles = ComponentStyles {
                    heading: *heading,
                    chapter_break,
                    ..base
                };
                let name = format!("s-{id}-h-{}-{chapter_break}", heading.name());
                assert_clean(&render(&theme, styles, &name, SAMPLE), &name);
            }
        }
        for caption in CaptionStyle::ALL {
            for position in [CaptionPosition::Below, CaptionPosition::Above] {
                let styles = ComponentStyles {
                    caption: *caption,
                    caption_position: position,
                    ..base
                };
                let name = format!("s-{id}-c-{}-{}", caption.name(), position.name());
                assert_clean(&render(&theme, styles, &name, SAMPLE), &name);
            }
        }
        for quote in QuoteStyle::ALL {
            let styles = ComponentStyles {
                quote: *quote,
                ..base
            };
            let name = format!("s-{id}-q-{}", quote.name());
            assert_clean(&render(&theme, styles, &name, SAMPLE), &name);
        }
        for list in ListStyle::ALL {
            let styles = ComponentStyles {
                list: *list,
                ..base
            };
            let name = format!("s-{id}-l-{}", list.name());
            assert_clean(&render(&theme, styles, &name, SAMPLE), &name);
        }
    }
}

#[test]
fn a_style_changes_only_its_own_component() {
    let theme = theme("blueprint");
    let base = theme.component_defaults();
    // No contents, no revision history: the only headings are the body's.
    let bare = |inputs: &mut TemplateInputs| inputs.toc_depth = 0;

    let headings = "= Chapter\n\n== Section\n\nText.\n";
    let figures = "#figure(image(\"/target/a.svg\"), kind: image, caption: [Title])\n";
    let quotes = "#quote(block: true)[Quoted.]\n";
    let lists = "- one\n  - two\n\n+ first\n  + second\n";
    let all = format!("{headings}\n{figures}\n{quotes}\n{lists}");
    let render_of = |styles: ComponentStyles, name: &str, body: &str| {
        render_with(&theme, styles, name, body, bare).bytes
    };

    // Each style changes the page where its component is ...
    for (label, changed) in [
        (
            "heading",
            ComponentStyles {
                heading: HeadingStyle::Block,
                ..base
            },
        ),
        (
            "caption",
            ComponentStyles {
                caption: CaptionStyle::Strip,
                ..base
            },
        ),
        (
            "quote",
            ComponentStyles {
                quote: QuoteStyle::Box,
                ..base
            },
        ),
        (
            "list",
            ComponentStyles {
                list: ListStyle::Square,
                ..base
            },
        ),
    ] {
        assert_ne!(
            render_of(base, &format!("o-{label}-0"), &all),
            render_of(changed, &format!("o-{label}-1"), &all),
            "{label}"
        );
    }

    // ... and leaves a document without that component as it was.
    let without = |parts: &[&str]| parts.join("\n");
    let no_headings = without(&["Text.", figures, quotes, lists]);
    let no_figures = without(&[headings, quotes, lists]);
    let no_quotes = without(&[headings, figures, lists]);
    let no_lists = without(&[headings, figures, quotes]);
    for (label, changed, body) in [
        (
            "heading",
            ComponentStyles {
                heading: HeadingStyle::Side,
                chapter_break: false,
                ..base
            },
            &no_headings,
        ),
        (
            "caption",
            ComponentStyles {
                caption: CaptionStyle::Plain,
                caption_position: CaptionPosition::Above,
                ..base
            },
            &no_figures,
        ),
        (
            "quote",
            ComponentStyles {
                quote: QuoteStyle::Mark,
                ..base
            },
            &no_quotes,
        ),
        (
            "list",
            ComponentStyles {
                list: ListStyle::Dash,
                ..base
            },
            &no_lists,
        ),
    ] {
        assert_eq!(
            render_of(base, &format!("o-{label}-2"), body),
            render_of(changed, &format!("o-{label}-3"), body),
            "{label}: a document without it must not change"
        );
    }
}

/// `chapters` chapters of `sections` sections, with subsections and deeper headings between; every
/// heading has a unique title and is followed by a paragraph that starts with a unique marker.
fn long_document(chapters: usize, sections: usize) -> String {
    // The body starts a page of its own, also when a chapter does not.
    let mut out = String::from("#pagebreak()\n\n");
    for c in 1..=chapters {
        let _ = write!(
            out,
            "= Chapter {c}x Title\n\nMarker-C{c} #lorem({})\n\n",
            12 + c * 5
        );
        for s in 1..=sections {
            let id = format!("{c}x{s}");
            let _ = write!(
                out,
                "== Section {id} Title\n\nMarker-S{id} #lorem({})\n\n",
                20 + (s * 37) % 90
            );
            if s % 2 == 0 {
                let _ = write!(
                    out,
                    "=== Sub {id} Title\n\nMarker-U{id} #lorem({})\n\n",
                    10 + (s * 53) % 70
                );
            }
            if s % 3 == 0 {
                let _ = write!(
                    out,
                    "==== Item {id} Title\n\nMarker-I{id} #lorem({})\n\n===== Detail {id} Title\n\nMarker-D{id} #lorem({})\n\n",
                    8 + (s * 29) % 50,
                    30 + (s * 11) % 60
                );
            }
        }
    }
    out
}

/// The text of every page of `pdf`.
fn page_texts(pdf: &Pdf) -> Vec<String> {
    let document = pdf_oxide::PdfDocument::from_bytes(pdf.bytes.clone()).unwrap();
    (0..pdf.pages)
        .map(|page| document.extract_text(page).unwrap())
        .collect()
}

/// The (1-based) page of the first of `pages` from `from` on that holds `needle`.
fn page_of(pages: &[String], from: usize, needle: &str) -> Option<usize> {
    pages
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, text)| text.contains(needle))
        .map(|(i, _)| i + 1)
}

/// What the document of `long_document` has: (level, title, marker).
fn headings_of(chapters: usize, sections: usize) -> Vec<(u8, String, String)> {
    let mut out = Vec::new();
    for c in 1..=chapters {
        out.push((1, format!("Chapter {c}x Title"), format!("Marker-C{c}")));
        for s in 1..=sections {
            let id = format!("{c}x{s}");
            out.push((2, format!("Section {id} Title"), format!("Marker-S{id}")));
            if s % 2 == 0 {
                out.push((3, format!("Sub {id} Title"), format!("Marker-U{id}")));
            }
            if s % 3 == 0 {
                out.push((4, format!("Item {id} Title"), format!("Marker-I{id}")));
                out.push((5, format!("Detail {id} Title"), format!("Marker-D{id}")));
            }
        }
    }
    out
}

/// The page number printed in the contents for `title`: the last number after it.
fn printed_page(contents: &str, title: &str) -> Option<usize> {
    let start = contents.find(title)? + title.len();
    let rest = &contents[start..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[test]
fn the_contents_the_bookmarks_and_the_headings_agree_in_every_heading_style() {
    let (chapters, sections) = (2, 7);
    let body = long_document(chapters, sections);
    let headings = headings_of(chapters, sections);
    for id in builtin_ids() {
        let theme = theme(id);
        for heading in HeadingStyle::ALL {
            for chapter_break in [true, false] {
                let styles = ComponentStyles {
                    heading: *heading,
                    chapter_break,
                    ..theme.component_defaults()
                };
                let what = format!("{id} {} break {chapter_break}", heading.name());
                let pdf = render_with(&theme, styles, &format!("t-{what}"), &body, |inputs| {
                    // Every design shows the contents down to this level (the datasheet shows
                    // two, whatever it is asked).
                    inputs.toc_depth = 2;
                    inputs.number_depth = 4;
                });
                assert_clean(&pdf, &what);
                let pages = page_texts(&pdf);
                // The body starts at the page of the first marker; what is before it is the
                // cover and the contents.
                let body_start = pages
                    .iter()
                    .position(|t| t.contains("Marker-C1"))
                    .unwrap_or_else(|| panic!("{what}: no body page"));
                let contents: String = pages[..body_start].join("\n");

                // The contents: every chapter and section shows the page it is on. The cover
                // is not counted in the page numbers of a design that has one.
                let cover = usize::from(*id != "datasheet");
                for (level, title, _) in &headings {
                    let physical = page_of(&pages, body_start, title)
                        .unwrap_or_else(|| panic!("{what}: {title} is not in the body"));
                    if *level <= 2 {
                        let printed = printed_page(&contents, title)
                            .unwrap_or_else(|| panic!("{what}: {title} is not in the contents"));
                        assert_eq!(
                            printed + cover,
                            physical,
                            "{what}: the contents say page {printed} for {title}, it is on page {physical}"
                        );
                    }
                }

                // The running header of blueprint names the chapter on the pages after the one
                // where it starts.
                if *id == "blueprint" {
                    assert!(
                        pages[body_start + 1].contains("Chapter 1x Title"),
                        "{what}: the running header does not name the chapter"
                    );
                }

                // The bookmarks: one for every numbered heading, in order, at its page.
                let document = lopdf::Document::load_mem(&pdf.bytes).unwrap();
                let toc = document.get_toc().unwrap().toc;
                assert_eq!(toc.len(), headings.len(), "{what}: bookmarks");
                for (mark, (_, title, _)) in toc.iter().zip(&headings) {
                    assert!(
                        mark.title.contains(title),
                        "{what}: bookmark {:?}, heading {title}",
                        mark.title
                    );
                    let physical = page_of(&pages, body_start, title).unwrap();
                    assert_eq!(mark.page, physical, "{what}: bookmark of {title}");
                }
            }
        }
    }
}

#[test]
fn a_heading_is_never_the_last_thing_on_a_page_in_any_heading_style() {
    // Many sections of every length, so that a heading falls at the foot of a page somewhere
    // unless the style keeps it with the text after it: its first paragraph starts on the same
    // page.
    let (chapters, sections) = (3, 12);
    let body = long_document(chapters, sections);
    let headings = headings_of(chapters, sections);
    for id in builtin_ids() {
        let theme = theme(id);
        for heading in HeadingStyle::ALL {
            for chapter_break in [true, false] {
                let styles = ComponentStyles {
                    heading: *heading,
                    chapter_break,
                    ..theme.component_defaults()
                };
                let what = format!("{id} {} break {chapter_break}", heading.name());
                let pdf = render_with(&theme, styles, &format!("p-{what}"), &body, |inputs| {
                    inputs.toc_depth = 0;
                });
                let pages = page_texts(&pdf);
                assert!(pdf.pages >= 8, "{what}: {} pages", pdf.pages);
                for (_, title, marker) in &headings {
                    let heading_page = page_of(&pages, 0, title).unwrap();
                    let text_page = page_of(&pages, 0, marker).unwrap();
                    assert_eq!(
                        heading_page, text_page,
                        "{what}: {title} is on page {heading_page}, its text starts on {text_page}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_chapter_starts_a_page_only_when_the_style_says_so() {
    let theme = theme("blueprint");
    let body = "= One\n\nText one.\n\n= Two\n\nText two.\n";
    let pages_of = |chapter_break: bool| {
        let styles = ComponentStyles {
            chapter_break,
            ..theme.component_defaults()
        };
        let pdf = render_with(
            &theme,
            styles,
            &format!("b-{chapter_break}"),
            body,
            |inputs| {
                inputs.toc_depth = 0;
            },
        );
        let texts = page_texts(&pdf);
        (
            page_of(&texts, 0, "Text one."),
            page_of(&texts, 0, "Text two."),
        )
    };
    let (one, two) = pages_of(true);
    assert_ne!(one, two, "a chapter starts a page");
    let (one, two) = pages_of(false);
    assert_eq!(one, two, "chapters flow one after the other");
}

#[test]
fn numbering_depth_and_switch_work_in_every_heading_style() {
    let body = long_document(1, 4);
    let headings = headings_of(1, 4);
    let numbered = |title: &str| title.starts_with(|c: char| c.is_ascii_digit() || c == '第');
    for id in builtin_ids() {
        let theme = theme(id);
        for heading in HeadingStyle::ALL {
            let styles = ComponentStyles {
                heading: *heading,
                ..theme.component_defaults()
            };
            // (the depth, how many of the levels 1, 2, 3 ... carry a number)
            for depth in [0u8, 1, 2] {
                let what = format!("{id} {} depth {depth}", heading.name());
                let pdf = render_with(&theme, styles, &format!("n-{what}"), &body, |inputs| {
                    inputs.number_depth = depth;
                });
                assert_clean(&pdf, &what);
                let document = lopdf::Document::load_mem(&pdf.bytes).unwrap();
                let toc = document.get_toc().unwrap().toc;
                assert_eq!(toc.len(), headings.len(), "{what}");
                for (mark, (level, title, _)) in toc.iter().zip(&headings) {
                    assert!(mark.title.contains(title), "{what}: {}", mark.title);
                    assert_eq!(
                        numbered(&mark.title),
                        *level <= depth,
                        "{what}: {:?} is level {level}",
                        mark.title
                    );
                }
            }
        }
    }
}
