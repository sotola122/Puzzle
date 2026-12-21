//! assemble → parse → render on the sample workspace in `tests/fixtures/ws`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::format_push_string,
    clippy::format_collect,
    reason = "integration tests fail by panicking and build expected text with format!"
)]

use std::path::{Path, PathBuf};

use puzzle_diag::Diagnostics;
use puzzle_doc::{
    Assembled, Body, Document, FenceOutput, Format, Image, RenderOptions, Source, assemble, parse,
};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ws")
}

fn load() -> (Assembled, Document) {
    let root = workspace();
    let target = root.join("docs");
    let entry = target.join("src/index.md");
    let assembled = assemble(&Source {
        entry: &entry,
        target_root: &target,
        workspace_root: &root,
        expand: None,
    })
    .unwrap();
    let doc = parse(&assembled).unwrap();
    (assembled, doc)
}

/// What the build would hand over: a figure for the diagram, code for the rest.
fn outputs(doc: &Document) -> Vec<FenceOutput> {
    doc.fences()
        .iter()
        .map(|f| match f.info.as_str() {
            "mermaid" => FenceOutput::Figure(vec![Image {
                path: "/gen/diagram-1.svg".into(),
                alt: "通知の流れ".into(),
                width: 320.0,
                height: 180.0,
            }]),
            _ => FenceOutput::Code,
        })
        .collect()
}

fn diagnostics(d: &Diagnostics) -> String {
    d.iter()
        .map(|d| {
            let at = d.span.as_ref().map_or(String::new(), |s| {
                format!(
                    "{}:{}:{}: ",
                    s.file.file_name().unwrap().to_string_lossy(),
                    s.line,
                    s.column
                )
            });
            format!("{at}[{}] {}\n", d.code, d.message)
        })
        .collect()
}

fn render(doc: &Document, format: Format) -> Body {
    doc.render(format, &RenderOptions::default(), &outputs(doc))
}

#[test]
fn assembled_text() {
    let (assembled, _) = load();
    insta::assert_snapshot!("assembled", assembled.text);
    let names: Vec<PathBuf> = assembled
        .inputs
        .iter()
        .map(|p| p.strip_prefix(workspace()).unwrap().to_path_buf())
        .collect();
    let expected: Vec<PathBuf> = [
        "docs/src/index.md",
        "docs/src/sections/protocol.md",
        "docs/assets/generated/frame.svg",
        "docs/src/sections/appendix.md",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(names, expected);
}

#[test]
fn meta_and_fences() {
    let (_, doc) = load();
    let meta = doc.meta();
    assert_eq!(meta.title, "気象観測ノード通信仕様書");
    assert_eq!(meta.doc_id.as_deref(), Some("SAMPLE-001"));
    assert_eq!(meta.version.as_deref(), Some("1.0"));
    assert_eq!(meta.date.as_deref(), Some("2026-12-06"));
    assert_eq!(meta.confidential.as_deref(), Some(""));
    assert_eq!(meta.stamps.as_deref().map(<[_]>::len), Some(3));
    assert_eq!(meta.cover_seed, Some(3));
    assert_eq!(meta.revisions.len(), 1);

    // mermaid, bash and text: the html fence is not listed
    let fences: Vec<(&str, &str, u32)> = doc
        .fences()
        .iter()
        .map(|f| {
            let span = f.span.as_ref().unwrap();
            (
                f.info.as_str(),
                span.file.file_name().unwrap().to_str().unwrap(),
                span.line,
            )
        })
        .collect();
    assert_eq!(
        fences,
        [
            ("mermaid", "protocol.md", 20),
            ("bash", "protocol.md", 25),
            ("text", "appendix.md", 12),
        ]
    );
}

#[test]
fn typst_body() {
    let (_, doc) = load();
    let body = render(&doc, Format::Typst);
    assert!(body.toc);
    insta::assert_snapshot!("typst_body", body.text);
    insta::assert_snapshot!("typst_diagnostics", diagnostics(&body.diagnostics));
}

#[test]
fn html_body() {
    let (_, doc) = load();
    let body = render(&doc, Format::Html);
    assert!(body.toc);
    insta::assert_snapshot!("html_body", body.text);
    insta::assert_snapshot!("html_diagnostics", diagnostics(&body.diagnostics));
}
