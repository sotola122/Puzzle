//! Snapshots of every `model` view used by `fixtures/model`: the Markdown
//! each fence in `spec/src/chapters/*.md` expands to.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// The fictional workspace, from the crate directory.
const FIXTURE: &str = "../../fixtures/model";

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

/// The chapter files, in sorted order.
fn chapter_files(root: &std::path::Path) -> Vec<PathBuf> {
    let chapters = root.join("spec/src/chapters");
    let mut files: Vec<PathBuf> = fs::read_dir(&chapters)
        .unwrap_or_else(|e| panic!("reading {}: {e}", chapters.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    files
}

/// The bodies of the `model` fences in `text`, in order: the lines between an
/// opening ```` ```model ```` line and its closing ```` ``` ```` line.
fn model_fences(text: &str) -> Vec<String> {
    let mut fences = Vec::new();
    let mut body: Option<String> = None;
    for line in text.lines() {
        if body.is_some() && line.trim() == "```" {
            fences.push(body.take().unwrap());
        } else if let Some(current) = body.as_mut() {
            current.push_str(line);
            current.push('\n');
        } else if line.trim() == "```model" {
            body = Some(String::new());
        }
    }
    assert!(body.is_none(), "unclosed model fence");
    fences
}

/// The `view:` value of a fence body.
fn view_name(body: &str) -> &str {
    body.lines()
        .find_map(|line| line.trim().strip_prefix("view:"))
        .map(|value| value.trim().trim_matches(['"', '\'']))
        .expect("model fence without a view")
}

#[test]
fn model_views() {
    let root = fixture_root();
    let workspace =
        puzzle_config::load(&root, &puzzle_config::Env::default()).expect("load workspace");
    let loaded =
        puzzle_build::model::load(&workspace).unwrap_or_else(|d| panic!("load model: {d:?}"));

    let mut fences: Vec<(String, String, String)> = Vec::new();
    for path in chapter_files(&root) {
        let stem = path
            .file_stem()
            .expect("chapter file without a stem")
            .to_string_lossy()
            .into_owned();
        let text =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
        for (index, body) in model_fences(&text).into_iter().enumerate() {
            let view = view_name(&body).to_owned();
            fences.push((format!("{view}-{stem}-{}", index + 1), view, body));
        }
    }

    let views: BTreeSet<&str> = fences.iter().map(|(_, view, _)| view.as_str()).collect();
    // Every view is used exactly once (31 views in the fixture).
    assert_eq!(fences.len(), views.len(), "every view used once: {views:?}");
    assert_eq!(views.len(), 31, "view count: {views:?}");

    for (name, _, body) in &fences {
        let markdown = puzzle_model::expand_view(&loaded.model, body)
            .unwrap_or_else(|d| panic!("expanding {name}: {d:?}"))
            .markdown;
        insta::assert_snapshot!(name.clone(), markdown);
    }
}
