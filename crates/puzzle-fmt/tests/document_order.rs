//! Numbering the sections of one document that spans several files.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

use puzzle_fmt::{
    FormatConfig, NumberMode, SectionCounters, SectionEffect, SectionPass, number_sections,
    try_format,
};

fn number(text: &str, counters: &mut SectionCounters) -> String {
    number_sections(
        text,
        &FormatConfig::default(),
        NumberMode::Add,
        counters,
        &[],
        &mut |_, _| Ok(()),
    )
    .unwrap()
}

const DOC: &str = "# Title\n\n## Alpha\n\n### Alpha one\n\n#### Deep\n\n### Alpha two\n\n## Beta\n\n### Beta one\n\n## Gamma\n";

#[test]
fn counters_continue_from_the_previous_file() {
    let mut counters = SectionCounters::default();
    let first = number("## First\n\n### Sub\n", &mut counters);
    assert_eq!(first, "## 1. First\n\n### 1.1. Sub\n");
    let second = number("## Second\n\n### Sub\n\n#### Deeper\n", &mut counters);
    assert_eq!(
        second,
        "## 2. Second\n\n### 2.1. Sub\n\n#### 2.1.1. Deeper\n"
    );
    // A deeper heading without its parent in this file continues the parent's number.
    let third = number("### More\n\n## Third\n", &mut counters);
    assert_eq!(third, "### 2.2. More\n\n## 3. Third\n");
}

#[test]
fn a_file_numbered_alone_starts_from_one() {
    let mut counters = SectionCounters::default();
    assert_eq!(number("## Only\n", &mut counters), "## 1. Only\n");
    let mut counters = SectionCounters::default();
    assert_eq!(number("## Only\n", &mut counters), "## 1. Only\n");
}

#[test]
fn wrong_numbers_are_replaced_by_the_continued_ones() {
    let mut counters = SectionCounters::default();
    number("## One\n\n## Two\n", &mut counters);
    assert_eq!(number("## 1. Three\n", &mut counters), "## 3. Three\n");
}

#[test]
fn splitting_a_text_at_any_blank_line_changes_nothing() {
    let whole = number(DOC, &mut SectionCounters::default());
    let lines: Vec<&str> = DOC.split_inclusive('\n').collect();
    let mut cuts = 0;
    for at in 1..lines.len() {
        if !lines[at - 1].trim().is_empty() {
            continue;
        }
        cuts += 1;
        let (head, tail) = (lines[..at].concat(), lines[at..].concat());
        let mut counters = SectionCounters::default();
        let parts = number(&head, &mut counters) + &number(&tail, &mut counters);
        assert_eq!(parts, whole, "cut before line {}", at + 1);
    }
    assert!(cuts > 5);
}

#[test]
fn includes_are_visited_in_document_order_with_the_counters_so_far() {
    let text =
        "## One\n\n[include](a.md)\n\n### Sub\n\n[include](b.md)\n\n## Two\n\n[include](c.md)\n";
    let mut seen: Vec<(usize, SectionCounters)> = Vec::new();
    let mut counters = SectionCounters::default();
    let out = number_sections(
        text,
        &FormatConfig::default(),
        NumberMode::Add,
        &mut counters,
        &[3, 7, 11],
        &mut |i, counters| {
            seen.push((i, *counters));
            // The included text has two H2 headings.
            number("## x\n\n## y\n", counters);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        out,
        "## 1. One\n\n[include](a.md)\n\n### 3.1. Sub\n\n[include](b.md)\n\n## 6. Two\n\n[include](c.md)\n"
    );
    let indexes: Vec<usize> = seen.iter().map(|(i, _)| *i).collect();
    assert_eq!(indexes, [0, 1, 2]);
    // The first include comes after One.
    let mut after_one = SectionCounters::default();
    number("## One\n", &mut after_one);
    assert_eq!(seen[0].1, after_one);
    assert_ne!(seen[1].1, seen[2].1);
    // c.md's two sections follow Two: 7 and 8.
    let mut end = SectionCounters::default();
    number(
        "## 1\n\n## 2\n\n## 3\n\n## 4\n\n## 5\n\n## 6\n\n## 7\n\n## 8\n",
        &mut end,
    );
    assert_eq!(counters, end);
}

#[test]
fn nothing_is_numbered_or_visited_in_keep_mode() {
    let mut visited = 0;
    let text = "## One\n\n[include](a.md)\n";
    let out = number_sections(
        text,
        &FormatConfig::default(),
        NumberMode::Keep,
        &mut SectionCounters::default(),
        &[3],
        &mut |_, _| {
            visited += 1;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(out, text);
    assert_eq!(visited, 0);
}

#[test]
fn numbering_a_formatted_text_equals_formatting_with_numbers() {
    let messy = "# T\n\n* a\n* b\n\n## Alpha\n\n+ c\n\n### 7. Sub\n\n## Beta {#beta}\n\nText\n";
    for mode in [
        NumberMode::Add,
        NumberMode::Update,
        NumberMode::Remove,
        NumberMode::Keep,
    ] {
        let config = FormatConfig::default();
        let at_once = try_format(messy, &config, mode).unwrap();
        let formatted = try_format(messy, &config, NumberMode::Keep).unwrap();
        let in_two = number_sections(
            &formatted,
            &config,
            mode,
            &mut SectionCounters::default(),
            &[],
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(in_two, at_once, "{mode:?}");
    }
}

#[test]
fn an_h1_after_the_title_is_a_chapter() {
    // The build takes the first H1 as the title and every later one as a chapter.
    let text = "# Title\n\n## Alpha\n\n# Part\n\n## Beta\n\n### Beta one\n";
    assert_eq!(
        number(text, &mut SectionCounters::default()),
        "# Title\n\n## 1. Alpha\n\n# 2. Part\n\n## 3. Beta\n\n### 3.1. Beta one\n"
    );
    // The title is the first H1 of the document, not of each file.
    let mut counters = SectionCounters::default();
    assert_eq!(
        number("# Title\n\n## A\n", &mut counters),
        "# Title\n\n## 1. A\n"
    );
    assert_eq!(
        number("# Part\n\n## B\n", &mut counters),
        "# 2. Part\n\n## 3. B\n"
    );
}

#[test]
fn a_chapter_h1_counts_even_when_its_text_cannot_be_rewritten() {
    let text = "# Title\n\nPart\n====\n\n#\n\n## Next\n";
    assert_eq!(
        number(text, &mut SectionCounters::default()),
        "# Title\n\nPart\n====\n\n#\n\n## 3. Next\n"
    );
}

#[test]
fn remove_strips_the_numbers_of_chapters_and_not_of_the_title() {
    let config = FormatConfig::default();
    let text = "# 1. Title\n\n# 2. Part\n\n## 3. Alpha\n";
    assert_eq!(
        try_format(text, &config, NumberMode::Remove).unwrap(),
        "# 1. Title\n\n# Part\n\n## Alpha\n"
    );
}

/// What numbering `text` from `entry` does to the counters.
fn effect_of(text: &str, entry: &SectionCounters) -> SectionEffect {
    let mut exit = *entry;
    let mut pass = SectionPass::new(text, &FormatConfig::default(), NumberMode::Add, &[]);
    pass.advance(text, &mut exit).unwrap();
    pass.effect(&exit)
}

#[test]
fn an_effect_takes_any_counters_to_where_numbering_the_text_would() {
    let texts = [
        "",
        "## A\n",
        "### A\n\n### B\n",
        "#### A\n\n### B\n\n#### C\n",
        "## A\n\n### B\n\n#### C\n\n## D\n\n#### E\n",
        "# Title\n\n### B\n",
        "# Part\n\n#### X\n",
    ];
    let mut entries = vec![SectionCounters::default()];
    let mut grow = SectionCounters::default();
    for text in [
        "# T\n",
        "## a\n\n### b\n\n#### c\n",
        "## d\n",
        "### e\n\n#### f\n\n#### g\n",
    ] {
        number(text, &mut grow);
        entries.push(grow);
    }
    for text in texts {
        for entry in &entries {
            let effect = effect_of(text, entry);
            for other in &entries {
                // The effect holds for entries in the same title state.
                if other.title_passed() != entry.title_passed() {
                    continue;
                }
                let mut expected = *other;
                number(text, &mut expected);
                let mut applied = *other;
                effect.apply(&mut applied).unwrap();
                assert_eq!(
                    applied, expected,
                    "{text:?} from {entry:?} applied to {other:?}"
                );
            }
        }
    }
}

#[test]
fn remove_in_document_order_leaves_only_the_documents_title() {
    let config = FormatConfig::default();
    let mut counters = SectionCounters::default();
    let mut remove = |text: &str| {
        number_sections(
            text,
            &config,
            NumberMode::Remove,
            &mut counters,
            &[],
            &mut |_, _| Ok(()),
        )
        .unwrap()
    };
    assert_eq!(remove("# 1. Title\n\n## 1. A\n"), "# 1. Title\n\n## A\n");
    // The first H1 of a later file is a chapter, not a title.
    assert_eq!(remove("# 2. Part\n\n## 3. B\n"), "# Part\n\n## B\n");
}
