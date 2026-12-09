//! Behaviour of each step of `format` and of `unnumber`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_fmt::{FormatConfig, ListMarker, NumberMode, NumberStyle, format, unnumber};

fn config(list_marker: ListMarker, depth: u8, style: NumberStyle) -> FormatConfig {
    FormatConfig {
        list_marker,
        numbering_depth: depth,
        numbering_style: style,
    }
}

/// Formats without touching section numbers.
fn fmt(text: &str) -> String {
    format(text, &FormatConfig::default(), NumberMode::Keep)
}

fn numbered(text: &str, mode: NumberMode, depth: u8, style: NumberStyle) -> String {
    format(text, &config(ListMarker::Dash, depth, style), mode)
}

// ---- list markers -------------------------------------------------------

#[test]
fn star_and_plus_markers_become_the_preferred_marker() {
    assert_eq!(fmt("* a\n* b\n"), "- a\n- b\n");
    assert_eq!(fmt("+ a\n+ b\n"), "- a\n- b\n");
    let star = config(ListMarker::Star, 4, NumberStyle::Dotted);
    assert_eq!(format("- a\n- b\n", &star, NumberMode::Keep), "* a\n* b\n");
    let plus = config(ListMarker::Plus, 4, NumberStyle::Dotted);
    assert_eq!(
        format("- a\n* b\n", &plus, NumberMode::Keep),
        "+ a\n\n* b\n"
    );
    assert_eq!(format("* a\n* b\n", &plus, NumberMode::Keep), "+ a\n+ b\n");
}

#[test]
fn markers_of_nested_lists_and_quotes_follow_the_preference() {
    assert_eq!(fmt("* a\n    * b\n        + c\n"), "- a\n  - b\n    - c\n");
    let plus = config(ListMarker::Plus, 4, NumberStyle::Dotted);
    assert_eq!(
        format("- a\n  - b\n\n> - q\n", &plus, NumberMode::Keep),
        "+ a\n  + b\n\n> + q\n"
    );
}

#[test]
fn task_list_items_follow_the_preference_too() {
    assert_eq!(fmt("* [ ] todo\n* [x] done\n"), "- [ ] todo\n- [x] done\n");
}

#[test]
fn lists_that_differ_only_by_marker_stay_two_lists() {
    // Merging them would turn two tight lists into one loose list.
    assert_eq!(fmt("- a\n\n* b\n"), "- a\n\n* b\n");
    assert_eq!(fmt("- a\n+ b\n"), "- a\n\n* b\n");
}

#[test]
fn markers_in_code_and_front_matter_are_not_touched() {
    let text = "---\nitems:\n  * a\n  + b\n---\n\n```\n* a\n+ b\n```\n\n    * code\n";
    assert_eq!(fmt(text), text);
}

// ---- ordered lists ------------------------------------------------------

#[test]
fn repeated_numbers_become_a_sequence() {
    assert_eq!(fmt("1. a\n1. b\n1. c\n"), "1. a\n2. b\n3. c\n");
}

#[test]
fn start_number_is_kept() {
    assert_eq!(fmt("3. a\n3. b\n3. c\n"), "3. a\n4. b\n5. c\n");
    assert_eq!(fmt("0. a\n0. b\n"), "0. a\n1. b\n");
    // dprint writes the second of two adjacent ordered lists with `)`.
    assert_eq!(
        fmt("1. a\n1. b\n\n7) c\n7) d\n"),
        "1. a\n2. b\n\n7) c\n8) d\n"
    );
}

#[test]
fn loose_lists_are_numbered_as_one_list() {
    assert_eq!(fmt("1. a\n\n1. b\n\n1. c\n"), "1. a\n\n2. b\n\n3. c\n");
}

#[test]
fn separate_lists_are_numbered_separately() {
    assert_eq!(
        fmt("1. a\n1. b\n\ntext\n\n1. c\n1. d\n"),
        "1. a\n2. b\n\ntext\n\n1. c\n2. d\n"
    );
}

#[test]
fn nested_lists_restart_under_each_parent() {
    assert_eq!(
        fmt("1. a\n   1. x\n   1. y\n1. b\n   1. z\n   1. w\n"),
        "1. a\n   1. x\n   2. y\n2. b\n   1. z\n   2. w\n"
    );
}

#[test]
fn wider_numbers_move_the_item_content_with_them() {
    let mut text = String::new();
    for i in 1..=10 {
        text.push_str("1. item\n");
        if i == 10 {
            text.push_str("   ```sh\n   echo ten\n   ```\n\n   - nested\n   1. sub\n   1. sub\n");
        }
    }
    text.push_str("1. eleven\n");
    let out = fmt(&text);
    let tail = "10. item\n    ```sh\n    echo ten\n    ```\n\n    - nested\n    1. sub\n    2. sub\n11. eleven\n";
    assert!(out.ends_with(tail), "{out}");
    assert!(out.starts_with("1. item\n2. item\n"), "{out}");
}

#[test]
fn numbers_in_code_are_not_touched() {
    let text = "    1. a\n    1. b\n\n```\n1. a\n1. b\n```\n";
    assert_eq!(fmt(text), text);
}

// ---- section numbers ----------------------------------------------------

const DOC: &str = "# 題\n\n## 概要 {#intro}\n\n### 詳細\n\n#### 補足\n\n## 次\n\n### 次の詳細\n";

#[test]
fn add_numbers_the_headings_within_the_depth() {
    let out = numbered(DOC, NumberMode::Add, 3, NumberStyle::Dotted);
    assert_eq!(
        out,
        "# 題\n\n## 1. 概要 {#intro}\n\n### 1.1. 詳細\n\n#### 1.1.1. 補足\n\n## 2. 次\n\n### 2.1. 次の詳細\n"
    );
    let out = numbered(DOC, NumberMode::Add, 2, NumberStyle::Plain);
    assert_eq!(
        out,
        "# 題\n\n## 1 概要 {#intro}\n\n### 1.1 詳細\n\n#### 補足\n\n## 2 次\n\n### 2.1 次の詳細\n"
    );
}

#[test]
fn add_replaces_numbers_already_there() {
    let text = "## 5. 概要\n\n### 9.9. 詳細\n\n## 7. 次\n";
    assert_eq!(
        numbered(text, NumberMode::Add, 4, NumberStyle::Dotted),
        "## 1. 概要\n\n### 1.1. 詳細\n\n## 2. 次\n"
    );
    let text = "## 5 概要\n\n### 9.9 詳細\n";
    assert_eq!(
        numbered(text, NumberMode::Add, 4, NumberStyle::Plain),
        "## 1 概要\n\n### 1.1 詳細\n"
    );
}

#[test]
fn only_numbers_of_the_level_and_style_are_section_numbers() {
    // `9.9` is not an H3 number in the dotted style, nor `7.` an H2 number in the
    // plain style: they stay part of the title.
    let text = "### 9.9 詳細\n\n## 7 次\n";
    assert_eq!(
        numbered(text, NumberMode::Remove, 4, NumberStyle::Dotted),
        text
    );
    let text = "## 7. 次\n\n### 1.1. 詳細\n";
    assert_eq!(
        numbered(text, NumberMode::Remove, 4, NumberStyle::Plain),
        text
    );
}

#[test]
fn add_keeps_numbers_of_headings_deeper_than_the_depth_but_update_removes_them() {
    let text = "## 概要\n\n### 詳細\n\n#### 1.1.1. 古い番号\n";
    assert_eq!(
        numbered(text, NumberMode::Add, 2, NumberStyle::Dotted),
        "## 1. 概要\n\n### 1.1. 詳細\n\n#### 1.1.1. 古い番号\n"
    );
    assert_eq!(
        numbered(text, NumberMode::Update, 2, NumberStyle::Dotted),
        "## 1. 概要\n\n### 1.1. 詳細\n\n#### 古い番号\n"
    );
}

#[test]
fn update_and_remove_keep_a_title_that_starts_with_a_number() {
    // An H4 deeper than the depth: `1.2` and `3.4` are not H4 numbers.
    let text = "## 概要\n\n#### 1.2 3.4 GHz\n";
    for mode in [NumberMode::Update, NumberMode::Remove] {
        let mut out = text.to_owned();
        for _ in 0..3 {
            out = numbered(&out, mode, 2, NumberStyle::Plain);
            assert!(out.ends_with("#### 1.2 3.4 GHz\n"), "{mode:?}: {out}");
        }
    }
    // An H4 number goes, and only once.
    let text = "## 概要\n\n#### 1.2.3 3.4 GHz\n";
    for mode in [NumberMode::Update, NumberMode::Remove] {
        let mut out = text.to_owned();
        for _ in 0..3 {
            out = numbered(&out, mode, 2, NumberStyle::Plain);
            assert!(out.ends_with("#### 3.4 GHz\n"), "{mode:?}: {out}");
        }
    }
}

#[test]
fn doubled_numbers_are_removed_together() {
    let text = "## 1. 1. 概要\n";
    assert_eq!(
        numbered(text, NumberMode::Update, 4, NumberStyle::Dotted),
        "## 1. 概要\n"
    );
}

#[test]
fn remove_strips_numbers_and_keeps_anchors() {
    let text = "# 題\n\n## 1. 概要 {#a}\n\n### 1.1. 詳細\n\n###### 1.1.1.1.1. 深い\n\n## 2.\n";
    assert_eq!(
        numbered(text, NumberMode::Remove, 4, NumberStyle::Dotted),
        "# 題\n\n## 概要 {#a}\n\n### 詳細\n\n###### 深い\n\n##\n"
    );
}

#[test]
fn keep_leaves_numbers_alone() {
    let text = "## 5. 概要\n\n### 9.9 詳細\n";
    assert_eq!(fmt(text), text);
}

#[test]
fn h1_and_headings_outside_the_root_are_not_numbered() {
    let text = "# 題\n\n> ## 引用の見出し\n\n- ## 項目の見出し\n\n```md\n## コードの見出し\n```\n\n    ## インデントしたコード\n\n<div>\n## HTML の中\n</div>\n\n## 本物\n";
    let out = numbered(text, NumberMode::Add, 4, NumberStyle::Dotted);
    assert!(out.starts_with("# 題\n"));
    assert!(out.contains("> ## 引用の見出し\n"));
    assert!(out.contains("- ## 項目の見出し\n"));
    assert!(out.contains("```md\n## コードの見出し\n```"));
    assert!(out.contains("    ## インデントしたコード\n"));
    assert!(out.contains("<div>\n## HTML の中\n</div>"));
    assert!(out.ends_with("## 1. 本物\n"), "{out}");
}

#[test]
fn skipped_levels_count_as_zero() {
    let text = "## 概要\n\n#### 飛んだ\n";
    assert_eq!(
        numbered(text, NumberMode::Add, 4, NumberStyle::Dotted),
        "## 1. 概要\n\n#### 1.0.1. 飛んだ\n"
    );
}

#[test]
fn numbers_glued_to_the_title_are_part_of_the_title() {
    let text = "## 2026年の動向\n\n## 5G\n\n## 1.5GHz 帯\n";
    assert_eq!(
        numbered(text, NumberMode::Add, 4, NumberStyle::Dotted),
        "## 1. 2026年の動向\n\n## 2. 5G\n\n## 3. 1.5GHz 帯\n"
    );
    assert_eq!(
        numbered(text, NumberMode::Remove, 4, NumberStyle::Dotted),
        text
    );
}

#[test]
fn headings_without_text_keep_the_anchor() {
    let added = numbered("## {#only}\n", NumberMode::Add, 4, NumberStyle::Dotted);
    assert_eq!(added, "## 1.{#only}\n");
    assert_eq!(
        numbered(&added, NumberMode::Update, 4, NumberStyle::Dotted),
        added
    );
    assert_eq!(
        numbered(&added, NumberMode::Remove, 4, NumberStyle::Dotted),
        "## {#only}\n"
    );
}

#[test]
fn setext_headings_are_numbered_after_they_become_atx() {
    assert_eq!(
        numbered(
            "題\n===\n\n概要\n---\n",
            NumberMode::Add,
            4,
            NumberStyle::Dotted
        ),
        "# 題\n\n## 1. 概要\n"
    );
}

// ---- unnumber -----------------------------------------------------------

#[test]
fn unnumber_strips_numbers_of_body_paragraphs_under_headings() {
    let text = "## 概要\n\n1.1.1 最初の段落\n続きの 1.2 はそのまま\n\n1.1.2. 次の段落\n";
    assert_eq!(
        unnumber(text),
        "## 概要\n\n最初の段落\n続きの 1.2 はそのまま\n\n次の段落\n"
    );
}

#[test]
fn unnumber_leaves_everything_that_is_not_a_body_paragraph() {
    let text = "1.1 前置き\n\n# 題\n\n1.2 H1 の下\n\n## 見出し\n\n- 1.2.3 項目\n\n> 1.2.4 引用\n\n| 1.2 |\n| --- |\n| 1.3 x |\n\n```\n1.1.1 コード\n```\n\n    1.1.2 インデント\n\n<div>\n1.1.3 HTML\n</div>\n";
    assert_eq!(unnumber(text), text);
}

#[test]
fn unnumber_requires_two_parts_and_a_blank() {
    let text = "## 見出し\n\n2026年 本文\n\n3 つの\n\n1.5GHz の帯域\n\n1.1\n\n1.2.3.  本文\n";
    assert_eq!(
        unnumber(text),
        "## 見出し\n\n2026年 本文\n\n3 つの\n\n1.5GHz の帯域\n\n1.1\n\n本文\n"
    );
}

#[test]
fn unnumber_keeps_line_breaks_and_everything_else() {
    let text = "## 見出し\r\n\r\n1.1.1 段落\r\n次の行\r\n\r\n* 項目\r\n";
    assert_eq!(
        unnumber(text),
        "## 見出し\r\n\r\n段落\r\n次の行\r\n\r\n* 項目\r\n"
    );
    assert_eq!(unnumber("段落\n"), "段落\n");
    assert_eq!(unnumber(""), "");
}

#[test]
fn unnumber_does_not_enter_front_matter() {
    let text = "---\ntitle: x\n---\n\n## 見出し\n\n1.1.1 段落\n";
    assert_eq!(unnumber(text), "---\ntitle: x\n---\n\n## 見出し\n\n段落\n");
}

// ---- Japanese, tables, fences, HTML ------------------------------------

#[test]
fn japanese_text_keeps_its_line_breaks_and_emphasis() {
    let text = "日本語の文章です。\n次の行も同じ段落です。\n\n日本語*強調*です。と *単独* で。\n";
    assert_eq!(
        fmt(text),
        "日本語の文章です。\n次の行も同じ段落です。\n\n日本語*強調*です。と _単独_ で。\n"
    );
}

#[test]
fn tables_are_aligned_by_display_width() {
    let text = "| 項目 | 説明 |\n|--|--|\n| あ | いろは |\n| abc | x |\n";
    assert_eq!(
        fmt(text),
        "| 項目 | 説明   |\n| ---- | ------ |\n| あ   | いろは |\n| abc  | x      |\n"
    );
}

#[test]
fn short_table_rows_are_padded_with_empty_cells() {
    assert_eq!(
        fmt("| a | b |\n|---|---|\n| 1 |\n"),
        "| a   | b   |\n| --- | --- |\n| 1   |     |\n"
    );
}

#[test]
fn code_blocks_keep_every_byte() {
    let text = "```sh\n  ls    -l\t\n\ttab\n\n    four  \n\n\n```\n\n~~~\n    indented\n~~~\n";
    let out = fmt(text);
    assert!(
        out.starts_with("```sh\n  ls    -l\t\n\ttab\n\n    four  \n\n\n```\n"),
        "{out}"
    );
    assert!(out.contains("\n    indented\n"), "{out}");
}

#[test]
fn code_blocks_inside_lists_keep_their_content() {
    let text = "- 項目\n\n  ```py\n    def f():   \n        return 1\n\n  ```\n";
    assert_eq!(fmt(text), text);
}

#[test]
fn front_matter_is_kept() {
    let text = "---\ntitle:   仕様\nlist:\n    - a\n# note\n---\n\n# 題\n";
    assert_eq!(fmt(text), text);
}

#[test]
fn html_blocks_keep_their_indentation() {
    let text = "<div>\n  <p>字下げ  そのまま</p>\n    <span>深い</span>\n</div>\n\n<!-- pdf-table: compact -->\n\n文中の <b>強調</b> と <br> と。\n";
    assert_eq!(fmt(text), text);
}

#[test]
fn line_breaks_are_normalised_to_lf() {
    assert_eq!(fmt("# 題\r\n\r\n本文\r\n続き\r\n"), "# 題\n\n本文\n続き\n");
}

#[test]
fn empty_and_blank_documents() {
    assert_eq!(fmt(""), "");
    assert_eq!(fmt("\n\n"), "");
    assert_eq!(unnumber("\n\n"), "\n\n");
}
