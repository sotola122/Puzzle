//! The fence step: classify every fence of a document, read the files its
//! description names, draw it with the DSL renderers and turn the result into
//! the `FenceOutput` the body writer places.
//!
//! Every fence is drawn once per form it is needed in (SVG for the PDF, and
//! for the HTML as well unless the kind has an HTML form: `apidoc`). The SVGs
//! are written to `.puzzle/<id>/diagrams/<fence>-<n>.svg` and are named by
//! `/gen/...` paths. Fences are drawn in parallel; results, diagnostics and
//! files read keep the order of the fences.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use puzzle_doc::{Fence, FenceOutput, Image};
use puzzle_dsl::{Classified, Input, Kind, Options, Output, Svg, Want};
use rayon::prelude::*;

use crate::dsl_cache;
use crate::fsio::{write_error, write_if_changed};

/// What the step needs besides the fences.
pub(crate) struct Env<'a> {
    /// `<root>/src`: the base of the paths an `apidoc` fence names.
    pub src_root: &'a Path,
    /// `.puzzle/<id>/diagrams`
    pub diagrams: &'a Path,
    /// `.puzzle/cache/dsl`
    pub cache: &'a Path,
    pub options: &'a Options,
    pub pdf: bool,
    pub html: bool,
}

/// The outputs of a document's fences, per output format, in fence order.
pub(crate) struct Outcome {
    /// For `Format::Typst`; all `Code` when no PDF was asked for.
    pub typst: Vec<FenceOutput>,
    /// For `Format::Html`; all `Code` when no HTML was asked for.
    pub html: Vec<FenceOutput>,
    pub diagnostics: Diagnostics,
    /// The files the descriptions read, for a `watch`.
    pub inputs: Vec<PathBuf>,
}

impl Outcome {
    /// Whether the HTML contains a fragment that needs the renderers' CSS.
    pub(crate) fn html_has_fragments(&self) -> bool {
        self.html
            .iter()
            .any(|output| matches!(output, FenceOutput::Html(_)))
    }
}

struct One {
    typst: FenceOutput,
    html: FenceOutput,
    diagnostics: Diagnostics,
    inputs: Vec<PathBuf>,
}

pub(crate) fn render(fences: &[Fence], env: &Env) -> Outcome {
    let results: Vec<One> = fences
        .par_iter()
        .enumerate()
        .map(|(index, fence)| one(index, fence, env))
        .collect();
    let mut outcome = Outcome {
        typst: Vec::with_capacity(results.len()),
        html: Vec::with_capacity(results.len()),
        diagnostics: Diagnostics::new(),
        inputs: Vec::new(),
    };
    for result in results {
        outcome.typst.push(result.typst);
        outcome.html.push(result.html);
        outcome.diagnostics.extend(result.diagnostics);
        outcome.inputs.extend(result.inputs);
    }
    outcome
}

fn one(index: usize, fence: &Fence, env: &Env) -> One {
    let mut diagnostics = Diagnostics::new();
    let kind = match puzzle_dsl::classify(&fence.info, &fence.source) {
        Classified::NotDsl => return plain(FenceOutput::Code),
        Classified::Removed { code, hint } => {
            let d = Diagnostic::new(
                code,
                format!("`{}` fences are no longer supported", fence.info),
            )
            .with_hint(hint);
            diagnostics.push(with_span(d, fence));
            return One {
                diagnostics,
                ..plain(FenceOutput::Failed)
            };
        }
        Classified::Dsl(kind) => kind,
    };

    let mut inputs = Vec::new();
    let Some(files) = read_files(kind, fence, env.src_root, &mut inputs, &mut diagnostics) else {
        return One {
            diagnostics,
            inputs,
            ..plain(FenceOutput::Failed)
        };
    };

    let prefix = format!("f{index}-");
    let input = Input {
        kind,
        source: &fence.source,
        files: &files,
        id_prefix: &prefix,
    };
    let mut draw = |want: Want| -> Option<Output> {
        match dsl_cache::render(env.cache, &input, env.options, want) {
            Ok(drawn) => {
                diagnostics.extend(located(drawn.warnings, kind, index, fence));
                Some(drawn.output)
            }
            Err(failure) => {
                let located = located(failure, kind, index, fence);
                let own_summary = located.iter().any(|d| {
                    d.code == codes::E_DSL_RENDER || d.code == codes::E_DSL_FILE_NOT_FOUND
                });
                diagnostics.extend(located);
                if !own_summary {
                    let d = Diagnostic::new(
                        codes::E_DSL_RENDER,
                        format!("the {kind} fence could not be rendered"),
                    );
                    diagnostics.push(with_span(d, fence));
                }
                None
            }
        }
    };

    // `apidoc` is the one kind with an HTML form; every other kind (and
    // `apidoc` in a PDF) is an SVG.
    let html_form = kind == Kind::ApiDoc;
    let svg_output = (env.pdf || (env.html && !html_form)).then(|| draw(Want::Svg));
    let html_output = (env.html && html_form).then(|| draw(Want::Html));

    let place = |output: Option<Output>, diagnostics: &mut Diagnostics| -> FenceOutput {
        match output {
            None => FenceOutput::Failed,
            Some(Output::Html(html)) => FenceOutput::Html(html),
            Some(Output::Svg(svgs)) => match write_images(&svgs, index, env.diagrams) {
                Ok(images) if html_form => FenceOutput::Table(images),
                Ok(images) => FenceOutput::Figure(images),
                Err(d) => {
                    diagnostics.push(with_span(d, fence));
                    FenceOutput::Failed
                }
            },
        }
    };

    let typst = match (&svg_output, env.pdf) {
        (Some(output), true) => place(output.clone(), &mut diagnostics),
        _ => FenceOutput::Code,
    };
    let html = match (html_output, svg_output) {
        (Some(output), _) => place(output, &mut diagnostics),
        (None, Some(output)) if env.html => place(output, &mut diagnostics),
        _ => FenceOutput::Code,
    };
    One {
        typst,
        html,
        diagnostics,
        inputs,
    }
}

fn plain(output: FenceOutput) -> One {
    One {
        typst: output.clone(),
        html: output,
        diagnostics: Diagnostics::new(),
        inputs: Vec::new(),
    }
}

/// The files the description names, as `(path as written, content)`; `None`
/// (with the reasons in `diagnostics`) when one cannot be read.
fn read_files(
    kind: Kind,
    fence: &Fence,
    src_root: &Path,
    inputs: &mut Vec<PathBuf>,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<(String, String)>> {
    let mut files = Vec::new();
    let mut complete = true;
    for relative in puzzle_dsl::references(kind, &fence.source) {
        let path = src_root.join(&relative);
        match fs::read_to_string(&path) {
            Ok(content) => {
                inputs.push(path);
                files.push((relative, content));
            }
            Err(e) => {
                complete = false;
                let reason = if e.kind() == io::ErrorKind::NotFound {
                    "file not found".to_owned()
                } else {
                    e.to_string()
                };
                let d = Diagnostic::new(
                    codes::E_DSL_FILE_NOT_FOUND,
                    format!("the {kind} fence reads {relative}: {reason}"),
                )
                .with_hint("the path is relative to the `src` directory of the target");
                diagnostics.push(with_span(d, fence));
            }
        }
    }
    complete.then_some(files)
}

/// Writes the SVGs as `<fence>-<n>.svg` (n from 1) and names them for the
/// body writer.
fn write_images(svgs: &[Svg], index: usize, diagrams: &Path) -> Result<Vec<Image>, Diagnostic> {
    let mut images = Vec::with_capacity(svgs.len());
    for (n, svg) in svgs.iter().enumerate() {
        let name = format!("{index}-{}.svg", n + 1);
        let path = diagrams.join(&name);
        write_if_changed(&path, svg.xml.as_bytes())
            .map_err(|e| write_error(codes::E_DSL_RENDER, &path, &e))?;
        images.push(Image {
            path: format!("/gen/{name}"),
            alt: svg.alt.clone(),
            width: svg.width,
            height: svg.height,
        });
    }
    Ok(images)
}

/// Puts the positions of a renderer's diagnostics (relative to the
/// description) into the Markdown file. Without the fence's position they
/// stay relative and the message names the fence instead.
fn located(diagnostics: Diagnostics, kind: Kind, index: usize, fence: &Fence) -> Diagnostics {
    match &fence.span {
        Some(span) => {
            // `span` is the opening fence line; the description starts on the next.
            let origin = Span {
                file: span.file.clone(),
                line: span.line + 1,
                column: 1,
            };
            puzzle_dsl::rebase(diagnostics, &origin)
        }
        None => diagnostics
            .into_iter()
            .map(|mut d| {
                d.message = format!("{kind} fence #{}: {}", index + 1, d.message);
                d
            })
            .collect(),
    }
}

fn with_span(d: Diagnostic, fence: &Fence) -> Diagnostic {
    match &fence.span {
        Some(span) => d.with_span(span.clone()),
        None => d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_diag::Severity;

    fn fence(info: &str, source: &str, line: Option<u32>) -> Fence {
        Fence {
            info: info.to_owned(),
            source: source.to_owned(),
            span: line.map(|line| Span {
                file: PathBuf::from("doc.md"),
                line,
                column: 1,
            }),
        }
    }

    fn render_in(dir: &Path, fences: &[Fence], pdf: bool, html: bool) -> Outcome {
        let options = Options::default();
        let diagrams = dir.join("diagrams");
        fs::create_dir_all(&diagrams).unwrap();
        render(
            fences,
            &Env {
                src_root: &dir.join("src"),
                diagrams: &diagrams,
                cache: &dir.join("cache"),
                options: &options,
                pdf,
                html,
            },
        )
    }

    const PACKET: &str = "title: T\ncols: 2\n\nB1: A = 1 @accent role=x\nB2: B @data role=y\n";

    #[test]
    fn ordinary_fences_are_code_without_diagnostics() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(dir.path(), &[fence("c", "int x;", Some(3))], true, true);
        assert_eq!(out.typst, [FenceOutput::Code]);
        assert_eq!(out.html, [FenceOutput::Code]);
        assert!(out.diagnostics.iter().next().is_none());
    }

    #[test]
    fn removed_fences_are_errors_with_their_code() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(
            dir.path(),
            &[fence("packet-table", "x", Some(8))],
            true,
            false,
        );
        assert_eq!(out.typst, [FenceOutput::Failed]);
        let d = out.diagnostics.iter().next().unwrap();
        assert_eq!(d.code, "PKT_E_TABLE_REMOVED");
        assert_eq!(d.span.as_ref().unwrap().line, 8);
    }

    #[test]
    fn a_packet_is_a_figure_with_its_title_as_alt_and_a_numbered_file() {
        let dir = tempfile::tempdir().unwrap();
        let fences = [fence("c", "x", None), fence("packet", PACKET, Some(2))];
        let out = render_in(dir.path(), &fences, true, true);
        for outputs in [&out.typst, &out.html] {
            let FenceOutput::Figure(images) = &outputs[1] else {
                panic!("{:?}", outputs[1]);
            };
            assert_eq!(images[0].path, "/gen/1-1.svg");
            assert_eq!(images[0].alt, "T");
            assert!(images[0].width > 0.0 && images[0].height > 0.0);
        }
        let svg = fs::read_to_string(dir.path().join("diagrams/1-1.svg")).unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("f1-"));
    }

    #[test]
    fn an_error_is_located_in_the_markdown_and_summarised() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(
            dir.path(),
            &[fence(
                "packet",
                "title: x\ncols: 8\n\nnot a field\n",
                Some(10),
            )],
            true,
            false,
        );
        assert_eq!(out.typst, [FenceOutput::Failed]);
        let all: Vec<_> = out.diagnostics.iter().collect();
        assert!(all.iter().all(|d| d.severity == Severity::Error));
        let own = all.iter().find(|d| d.code.starts_with("PKT_E")).unwrap();
        // Description line 4 is Markdown line 10 + 1 + 3.
        assert_eq!(own.span.as_ref().unwrap().file, Path::new("doc.md"));
        assert_eq!(own.span.as_ref().unwrap().line, 14);
        assert!(all.iter().any(|d| d.code == codes::E_DSL_RENDER));
    }

    #[test]
    fn without_a_position_the_message_names_the_fence() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(
            dir.path(),
            &[fence("c", "", None), fence("packet", "cols: 8\n", None)],
            true,
            false,
        );
        let d = out.diagnostics.iter().next().unwrap();
        assert!(d.message.starts_with("packet fence #2: "), "{}", d.message);
    }

    #[test]
    fn an_apidoc_without_its_spec_fails_with_file_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(
            dir.path(),
            &[fence("apidoc", "source: api.yml\n", Some(1))],
            true,
            true,
        );
        assert_eq!(out.typst, [FenceOutput::Failed]);
        assert_eq!(out.html, [FenceOutput::Failed]);
        let codes_found: Vec<_> = out.diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes_found, [codes::E_DSL_FILE_NOT_FOUND]);
    }

    #[test]
    fn apidoc_is_a_table_in_the_pdf_and_html_in_the_html() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src/specs")).unwrap();
        fs::write(
            dir.path().join("src/specs/api.yml"),
            "apiVersion: interface-spec/v1\ninfo:\n  id: demo\n  title: Demo\n  version: 1.0.0\noperations:\n  - id: ping\n    title: Ping\n    interfaceType: api\n    transport: http\n    pattern: requestResponse\n    address:\n      kind: path\n      method: GET\n      value: /ping\n",
        )
        .unwrap();
        let out = render_in(
            dir.path(),
            &[fence("apidoc", "source: specs/api.yml\n", Some(1))],
            true,
            true,
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.severity == Severity::Warning)
        );
        assert!(matches!(&out.typst[0], FenceOutput::Table(images) if images.len() == 1));
        assert!(matches!(&out.html[0], FenceOutput::Html(h) if !h.is_empty()));
        assert!(out.html_has_fragments());
        assert_eq!(out.inputs, [dir.path().join("src/specs/api.yml")]);
    }

    #[test]
    fn a_format_that_was_not_asked_for_is_not_drawn() {
        let dir = tempfile::tempdir().unwrap();
        let out = render_in(dir.path(), &[fence("packet", PACKET, Some(1))], false, true);
        assert_eq!(out.typst, [FenceOutput::Code]);
        assert!(matches!(out.html[0], FenceOutput::Figure(_)));
    }
}
