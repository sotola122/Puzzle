//! The sample documents in `tests/fixtures`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::path::PathBuf;

use puzzle_fmt::{FormatConfig, ListMarker, NumberMode, NumberStyle, format, unnumber};

fn fixtures() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut all: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(path).unwrap())
        })
        .collect();
    all.sort();
    assert!(all.len() >= 6);
    all
}

fn fixture(name: &str) -> String {
    fixtures().into_iter().find(|(n, _)| n == name).unwrap().1
}

fn fmt(text: &str) -> String {
    format(text, &FormatConfig::default(), NumberMode::Keep)
}

#[test]
fn format_is_idempotent_on_every_fixture() {
    for (name, text) in fixtures() {
        for list_marker in [ListMarker::Dash, ListMarker::Star, ListMarker::Plus] {
            for numbering_style in [NumberStyle::Dotted, NumberStyle::Plain] {
                for numbering_depth in [1, 3, 5] {
                    let config = FormatConfig {
                        list_marker,
                        numbering_depth,
                        numbering_style,
                    };
                    for mode in [
                        NumberMode::Keep,
                        NumberMode::Add,
                        NumberMode::Update,
                        NumberMode::Remove,
                    ] {
                        let once = format(&text, &config, mode);
                        let twice = format(&once, &config, mode);
                        assert_eq!(once, twice, "{name} {config:?} {mode:?}");
                    }
                }
            }
        }
        let once = unnumber(&text);
        assert_eq!(once, unnumber(&once), "{name} unnumber");
    }
}

#[test]
fn fixture_code_blocks_keep_every_byte() {
    let out = fmt(&fixture("fences.md"));
    for line in [
        "```sh\n  ls    -l\t\n\ttab-indented\n\n    four spaces\n\n\n```\n",
        "~~~yaml\n",
        "key:   value\n- not: a list\n# not a heading\n",
        "```inner\n1. x\n1. y\n```\n",
        "\n    indented code block\n    1. x\n    1. x\n",
        "  ```py\n    def f():   \n        return 1\n\n  ```\n",
        "   ```text\n   ## not a heading\n   * not a list\n   ```\n",
    ] {
        // `~~~` fences are written with backticks; the content is what must not change.
        let expected = line.replace("~~~yaml\n", "```yaml\n");
        assert!(out.contains(&expected), "missing {expected:?} in\n{out}");
    }
}

#[test]
fn fixture_front_matter_and_html_are_kept() {
    let spec = fixture("spec.md");
    let front_matter = &spec[..spec.find("\n---\n\n").unwrap() + 5];
    assert!(fmt(&spec).starts_with(front_matter));
    let html = fixture("html.md");
    let out = fmt(&html);
    assert!(
        out.contains("<div>\n  <p>字下げは  そのまま</p>\n    <span>深い字下げ</span>\n</div>\n")
    );
    assert!(out.contains("<table>\n<tr><td>1</td><td>2</td></tr>\n</table>\n"));
    assert!(out.contains("<!-- pdf-table: compact -->\n"));
}

#[test]
fn fixture_numbers_follow_the_predecessor_where_it_was_right() {
    let numbers = fixture("numbers.md");
    let config = FormatConfig {
        numbering_depth: 3,
        ..FormatConfig::default()
    };
    let out = format(&numbers, &config, NumberMode::Add);
    for heading in [
        "## 1. 最初の章 {#first}\n",
        "### 1.1. 古い番号\n",
        "#### 1.1.1. 深い見出し\n",
        "##### 5G の見出し\n",
        "###### 2026年の見出し\n",
        "## 2. 3つの原則\n",
        "### 2.1. 番号が飛んだ\n",
        "#### 2.1.1. 見出し {#anchor_1}\n",
        "## 3. 2026年の動向\n",
        "## 4. 5G\n",
        "## 5.{#only-anchor}\n",
        "```text\n## 1. コードの中\n1.1.1 コードの中\n```\n",
    ] {
        assert!(out.contains(heading), "missing {heading:?} in\n{out}");
    }
}

#[test]
fn fixture_paragraph_numbers_are_removed_only_from_body_paragraphs() {
    let numbers = fixture("numbers.md");
    let out = unnumber(&numbers);
    for kept in [
        "前置きの段落 1.1 は本文。\n",
        "1.5 見出しより前の数字で始まる段落\n",
        "- 1.1.3 リストの項目は触らない\n",
        "> 1.1.4 引用は触らない\n",
        "1.5GHz の帯域\n",
        "```text\n## 1. コードの中\n1.1.1 コードの中\n```\n",
    ] {
        assert!(out.contains(kept), "missing {kept:?} in\n{out}");
    }
    assert!(out.contains("\n番号つきの最初の段落\n続きの行 1.2 はそのまま。\n"));
    assert!(out.contains("\n番号つきの次の段落\n"));
    assert_eq!(numbers.lines().count(), out.lines().count());
}
