//! The assets step of a target: draw.io drawings and `WaveDrom` JSON files to
//! SVG files under `<root>/assets/generated/`.
//!
//! The files under `assets/generated/` are drawn before any document is read,
//! so the `WaveDrom` ones are in the colours of the profile. A build draws them
//! again in the colours of the document it builds, into `<diagrams>/wavedrom/`
//! ([`document_wavedrom`]), and the Markdown is assembled to point there.

use std::fs;
use std::path::{Path, PathBuf};

use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use puzzle_dsl::{Input, Kind, Want};

use crate::drawio::{self, Launch};
use crate::dsl_cache;
use crate::fsio::{write_error, write_if_changed};

/// What the step needs besides the target.
pub(crate) struct Tools<'a> {
    pub launch: &'a Launch,
    /// Options of the DSL renderers for this target.
    pub dsl: &'a puzzle_dsl::Options,
}

/// What the step found out.
#[derive(Debug, Default)]
pub(crate) struct Output {
    /// The source files, for a `watch`.
    pub inputs: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
}

/// Where a target's generated files go.
pub(crate) fn generated_dir(target: &Target) -> PathBuf {
    target.root.join("assets").join("generated")
}

/// The directory of the `WaveDrom` SVGs the Markdown names, and the name of
/// the directory under `<diagrams>` that holds the document's own copies.
pub(crate) fn wavedrom_dir(target: &Target) -> (PathBuf, &'static str) {
    (generated_dir(target).join("wavedrom"), "wavedrom")
}

fn wavedrom_sources(target: &Target) -> PathBuf {
    target
        .root
        .join("assets")
        .join("resources")
        .join("wavedrom")
        .join("json")
}

fn dsl_cache_dir(workspace: &Workspace) -> PathBuf {
    workspace.root.join(".puzzle").join("cache").join("dsl")
}

/// The `WaveDrom` SVGs in the colours of one document, written to
/// `<diagrams>/wavedrom/`. `options` is the document's.
pub(crate) fn document_wavedrom(
    workspace: &Workspace,
    target: &Target,
    diagrams: &Path,
    options: &puzzle_dsl::Options,
) -> Output {
    let mut output = Output::default();
    wavedrom_files(
        &wavedrom_sources(target),
        &diagrams.join(wavedrom_dir(target).1),
        &dsl_cache_dir(workspace),
        options,
        &mut output,
    );
    output
}

pub(crate) fn run(workspace: &Workspace, target: &Target, tools: &Tools) -> Output {
    let resources = target.root.join("assets").join("resources");
    let generated = generated_dir(target);

    let exported = drawio::export_all(&drawio::Job {
        tool: &workspace.tools.drawio,
        launch: tools.launch,
        cache: &workspace.root.join(".puzzle").join("cache").join("drawio"),
        sources: &resources.join("drawio"),
        generated: &generated.join("drawio"),
    });
    let mut output = Output {
        inputs: exported.inputs,
        diagnostics: exported.diagnostics,
    };
    wavedrom_files(
        &wavedrom_sources(target),
        &wavedrom_dir(target).0,
        &dsl_cache_dir(workspace),
        tools.dsl,
        &mut output,
    );
    output
}

/// `json/<name>.json` to `wavedrom/<name>.svg`.
fn wavedrom_files(
    sources: &Path,
    generated: &Path,
    cache: &Path,
    options: &puzzle_dsl::Options,
    out: &mut Output,
) {
    let files = match drawio::source_files(sources, "json") {
        Ok(files) => files,
        Err(e) => {
            out.diagnostics.push(Diagnostic::new(
                codes::E_DSL_RENDER,
                format!("cannot read {}: {e}", sources.display()),
            ));
            return;
        }
    };
    for file in files {
        out.inputs.push(file.clone());
        let source = match fs::read_to_string(&file) {
            Ok(source) => source,
            Err(e) => {
                out.diagnostics.push(Diagnostic::new(
                    codes::E_DSL_RENDER,
                    format!("cannot read {}: {e}", file.display()),
                ));
                continue;
            }
        };
        let stem = file
            .file_stem()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        let at_file = |d: Diagnostic| {
            d.with_span(Span {
                file: file.clone(),
                line: 1,
                column: 1,
            })
        };
        // The SVGs are referenced as images, so the ids only need to differ
        // between files.
        let prefix = format!("wd-{stem}-");
        let input = Input {
            id_prefix: &prefix,
            ..Input::new(Kind::WaveDrom, &source)
        };
        let svgs = match dsl_cache::render(cache, &input, options, Want::Svg) {
            Ok(drawn) => {
                out.diagnostics
                    .extend(drawn.warnings.into_iter().map(at_file).collect());
                match drawn.output {
                    puzzle_dsl::Output::Svg(svgs) => svgs,
                    puzzle_dsl::Output::Html(_) => {
                        out.diagnostics.push(at_file(Diagnostic::new(
                            codes::E_DSL_RENDER,
                            "the wavedrom renderer returned HTML where SVG was asked for",
                        )));
                        continue;
                    }
                }
            }
            Err(diagnostics) => {
                out.diagnostics
                    .extend(diagnostics.into_iter().map(at_file).collect());
                continue;
            }
        };
        for (index, svg) in svgs.iter().enumerate() {
            let name = if index == 0 {
                format!("{stem}.svg")
            } else {
                format!("{stem}-{}.svg", index + 1)
            };
            let path = generated.join(name);
            if let Err(e) = write_if_changed(&path, svg.xml.as_bytes()) {
                out.diagnostics
                    .push(write_error(codes::E_DSL_RENDER, &path, &e));
            }
        }
    }
}
