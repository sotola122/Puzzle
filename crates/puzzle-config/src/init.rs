//! The files `puzzle init` writes. Nothing here touches the file system: the
//! caller checks for conflicts (`E_INIT_CONFLICT`) and writes.

use std::fmt::Write as _;
use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use toml::Value;

use crate::parse_table;

/// The id and root of the target `init` creates without `--root`.
const DEFAULT_NAME: &str = "docs";

const PROFILE: &str = r#"# Puzzle build profile, version 2.
# `puzzle schema profile` prints every key with its type and limits.
version = "2"

[document]
logo = "config/assets/logo.svg"
# company = "Example Inc."
# department = "Engineering"
# confidential = "Confidential"
# watermark = "Draft"

[lint]
presets = ["ja-spacing", "links"]
"#;

const GITIGNORE: &str = ".puzzle/\ndist/\n.env\n";

/// A neutral mark and the word "Logo": a stand-in to replace with a real logo.
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="48" viewBox="0 0 160 48">
  <rect x="4" y="4" width="40" height="40" rx="6" fill="#2b5797"/>
  <path d="M14 34 L24 12 L34 34 Z" fill="none" stroke="#ffffff" stroke-width="3" stroke-linejoin="round"/>
  <circle cx="24" cy="27" r="3" fill="#3aa0c8"/>
  <text x="56" y="32" font-family="sans-serif" font-size="22" font-weight="bold" fill="#16181d">Logo</text>
</svg>
"##;

/// `^[a-z0-9-]+$`, the rule for target ids and roots.
pub fn check_target_name(name: &str) -> Result<(), Diagnostics> {
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if valid {
        Ok(())
    } else {
        Err(Diagnostic::new(
            codes::E_USAGE,
            format!("`{name}` is not a valid target name; use lowercase letters, digits and `-`"),
        )
        .into())
    }
}

fn targets_file(name: &str) -> String {
    format!(
        "# Puzzle build targets: one [[targets]] entry per document.\n\n[[targets]]\nid = \"{name}\"\nroot = \"{name}\"\n"
    )
}

/// Title of the sample document: the name with words capitalised.
fn title_of(name: &str) -> String {
    name.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            chars
                .next()
                .map_or_default(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn sample_document(name: &str) -> String {
    format!(
        r#"---
doc-id: DOC-0001
version: "1.0"
date: 2026-01-01
author: Your Name
revisions:
  - version: "1.0"
    date: 2026-01-01
    note: First version
---

# {title}

## Overview

This is a sample document. Edit `src/index.md`, split long documents into files
with `[include](chapter.md)` lines, and run `puzzle build`.

> [!NOTE]
> Alerts, tables, code and diagrams are typeset by the theme.

## Contents

| Item | Description |
| --- | --- |
| Source | Markdown under `src/` |
| Output | PDF and HTML under `dist/` |

```mermaid
flowchart LR
  A[Markdown] --> B[Puzzle] --> C[PDF]
```
"#,
        title = title_of(name)
    )
}

/// The files of the document `name`: its sample source and the empty
/// directories for draw.io and `WaveDrom` sources. Paths are relative to the
/// workspace root.
pub fn init_document_files(name: &str) -> Vec<(PathBuf, String)> {
    vec![
        (
            PathBuf::from(format!("{name}/src/index.md")),
            sample_document(name),
        ),
        (
            PathBuf::from(format!("{name}/assets/resources/drawio/.gitkeep")),
            String::new(),
        ),
        (
            PathBuf::from(format!("{name}/assets/resources/wavedrom/json/.gitkeep")),
            String::new(),
        ),
    ]
}

/// The files `puzzle init` writes into a new workspace (paths relative to the
/// root, contents complete). Without a name that is the target `docs`; with
/// `--root <name>`, the same shared files and a target `<name>` (no `docs/`).
/// `root_name` must have passed [`check_target_name`].
///
/// Adding a document to an existing workspace takes only
/// [`init_document_files`] and [`add_target`]; the shared files stay untouched.
pub fn init_files(root_name: Option<&str>) -> Vec<(PathBuf, String)> {
    let name = root_name.unwrap_or(DEFAULT_NAME);
    debug_assert!(check_target_name(name).is_ok());
    let mut files = vec![
        (PathBuf::from("build-targets.toml"), targets_file(name)),
        (
            PathBuf::from("config/build-profile.toml"),
            PROFILE.to_owned(),
        ),
        (PathBuf::from("config/assets/logo.svg"), LOGO.to_owned()),
    ];
    files.extend(init_document_files(name));
    files.push((PathBuf::from(".gitignore"), GITIGNORE.to_owned()));
    files
}

/// `build-targets.toml` with a `[[targets]]` block for `name` appended
/// (`id` and `root` both `name`). `E_INIT_CONFLICT` when the id exists.
pub fn add_target(targets_text: &str, name: &str) -> Result<String, Diagnostics> {
    check_target_name(name)?;
    let table = parse_table(std::path::Path::new("build-targets.toml"), targets_text)?;
    let taken = table
        .get("targets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|t| t.get("id").and_then(Value::as_str) == Some(name));
    if taken {
        return Err(Diagnostic::new(
            codes::E_INIT_CONFLICT,
            format!("build-targets.toml already has a target `{name}`"),
        )
        .into());
    }
    let mut text = targets_text.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.is_empty() {
        text.push('\n');
    }
    let _ = write!(text, "[[targets]]\nid = \"{name}\"\nroot = \"{name}\"\n");
    Ok(text)
}
