//! Whole-target build: assets, assemble, parse, render the body, compile the
//! PDF and finish the HTML. Also `assets` alone and `clean`.
//!
//! DSL fences are drawn once per target (`fences.rs`) and the SVGs are kept
//! in `.puzzle/<id>/diagrams/`; the results are cached in
//! `.puzzle/cache/dsl/` (`dsl_cache.rs`).
//! The crate reads no environment variables; everything comes in through
//! arguments.

mod assets;
mod clean;
#[cfg(test)]
mod diagram_colors;
mod drawio;
mod dsl_cache;
mod fences;
mod fsio;
mod inputs;
mod label;
pub mod model;
mod svg;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_doc::{Document, Format, Source};
use puzzle_html::HtmlJob;
use puzzle_pdf::{FontSet, PdfJob};
use puzzle_theme::{Roots, Theme};
use rayon::prelude::*;

use crate::drawio::Launch;
use crate::fsio::{write_atomic, write_error, write_if_changed};

pub use clean::clean;

/// Which outputs to build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Formats {
    pub pdf: bool,
    pub html: bool,
}

impl Default for Formats {
    /// The PDF only, as `build` without `--format`.
    fn default() -> Self {
        Self {
            pdf: true,
            html: false,
        }
    }
}

/// Settings that are not part of the workspace files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildOptions {
    /// PDF creation time as Unix seconds (`SOURCE_DATE_EPOCH`). `None` is the
    /// current time.
    pub timestamp: Option<i64>,
}

/// Progress notifications. Called from the threads that build the targets.
/// `assets` reports its targets with the same two events.
#[derive(Debug)]
pub enum Event<'a> {
    TargetStarted {
        id: &'a str,
    },
    TargetFinished {
        id: &'a str,
        ok: bool,
        duration: Duration,
    },
}

pub trait Reporter: Sync {
    fn event(&self, event: Event);
}

/// A reporter that ignores every event.
#[derive(Debug)]
pub struct Silent;

impl Reporter for Silent {
    fn event(&self, _event: Event) {}
}

/// The outcome for one target.
#[derive(Debug, Clone, Default)]
pub struct TargetReport {
    pub id: String,
    /// The document's title; empty when the document could not be read far
    /// enough to know it.
    pub title: String,
    /// The PDF, when it was written.
    pub pdf: Option<PathBuf>,
    pub pages: Option<usize>,
    /// The HTML file, when it was written.
    pub html: Option<PathBuf>,
    /// Files the build read (the entry, includes and images, the draw.io and
    /// `WaveDrom` sources, the HTML stylesheets), the set a `watch` would
    /// observe.
    pub inputs: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
    pub duration: Duration,
}

impl TargetReport {
    pub fn ok(&self) -> bool {
        !self.diagnostics.has_errors()
    }
}

#[derive(Debug, Clone, Default)]
pub struct BuildReport {
    /// One entry per built target, in workspace order.
    pub targets: Vec<TargetReport>,
    /// Problems that belong to no target: an unknown target id, the theme,
    /// the fonts.
    pub diagnostics: Diagnostics,
}

impl BuildReport {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.has_errors() || self.targets.iter().any(|t| !t.ok())
    }
}

/// Builds the named targets, or every enabled target when `targets` is empty.
/// Targets are built in parallel; a target with an error diagnostic writes no
/// output and does not stop the others.
pub fn build(
    workspace: &Workspace,
    targets: &[String],
    formats: Formats,
    options: &BuildOptions,
    reporter: &dyn Reporter,
) -> BuildReport {
    build_with(workspace, targets, formats, Mode::Output, options, reporter)
}

/// Builds the HTML of one target for the review in the browser: the text of the normal HTML,
/// with the source of each block on its element (see [`puzzle_doc::parse_located`]). It is
/// written to `.puzzle/<id>/review.html`; the files of the target stay as they are.
pub fn review(workspace: &Workspace, target: &str) -> BuildReport {
    let formats = Formats {
        pdf: false,
        html: true,
    };
    build_with(
        workspace,
        &[target.to_owned()],
        formats,
        Mode::Review,
        &BuildOptions::default(),
        &Silent,
    )
}

/// What the HTML is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The files of the target.
    Output,
    /// The page of `puzzle review`.
    Review,
}

fn build_with(
    workspace: &Workspace,
    targets: &[String],
    formats: Formats,
    mode: Mode,
    options: &BuildOptions,
    reporter: &dyn Reporter,
) -> BuildReport {
    let mut report = BuildReport::default();
    let selected = match select(workspace, targets) {
        Ok(selected) => selected,
        Err(d) => {
            report.diagnostics = d;
            return report;
        }
    };
    let Some(first) = selected.first() else {
        return report;
    };
    if !formats.pdf && !formats.html {
        return report;
    }

    // The theme and the fonts are not overlay settings: any target's profile
    // has the same values.
    let shared = match Shared::load(workspace, first, formats) {
        Ok(shared) => shared,
        Err(d) => {
            report.diagnostics = d;
            return report;
        }
    };

    report.targets = selected
        .par_iter()
        .map(|target| build_target(workspace, target, &shared, formats, mode, options, reporter))
        .collect();
    report
}

/// Runs only the assets step (draw.io and `WaveDrom` to SVG) for the named
/// targets, or every enabled target when `targets` is empty.
pub fn assets(workspace: &Workspace, targets: &[String], reporter: &dyn Reporter) -> Diagnostics {
    let selected = match select(workspace, targets) {
        Ok(selected) => selected,
        Err(d) => return d,
    };
    let Some(first) = selected.first() else {
        return Diagnostics::new();
    };
    let theme = match puzzle_theme::resolve(&first.profile.theme.id, &workspace.root) {
        Ok(theme) => theme,
        Err(d) => return d,
    };
    let palette = match inputs::color_theme(&theme, &first.profile, None) {
        Ok(palette) => palette,
        Err(d) => return d,
    };
    let launch = Launch::detect(&workspace.tools.drawio);

    let per_target: Vec<Diagnostics> = selected
        .par_iter()
        .map(|target| {
            reporter.event(Event::TargetStarted { id: &target.id });
            let start = Instant::now();
            let dsl = inputs::dsl_options(&theme, &palette, &target.profile);
            let out = assets::run(
                workspace,
                target,
                &assets::Tools {
                    launch: &launch,
                    dsl: &dsl,
                },
            );
            reporter.event(Event::TargetFinished {
                id: &target.id,
                ok: !out.diagnostics.has_errors(),
                duration: start.elapsed(),
            });
            out.diagnostics
        })
        .collect();
    let mut all = Diagnostics::new();
    for diagnostics in per_target {
        add(&mut all, diagnostics);
    }
    all
}

pub(crate) fn select<'a>(
    workspace: &'a Workspace,
    names: &[String],
) -> Result<Vec<&'a Target>, Diagnostics> {
    if names.is_empty() {
        return Ok(workspace.targets.iter().collect());
    }
    let known: Vec<&str> = workspace.targets.iter().map(|t| t.id.as_str()).collect();
    let mut unknown = Diagnostics::new();
    for name in names {
        if !known.contains(&name.as_str()) {
            unknown.push(
                Diagnostic::new(codes::E_TARGET_UNKNOWN, format!("unknown target `{name}`"))
                    .with_hint(format!("enabled targets: {}", known.join(", "))),
            );
        }
    }
    if unknown.has_errors() {
        return Err(unknown);
    }
    Ok(workspace
        .targets
        .iter()
        .filter(|t| names.contains(&t.id))
        .collect())
}

/// What every target of a run shares.
struct Shared {
    theme: Theme,
    /// Loaded only when a PDF is built (and then the PDF is built): the HTML
    /// names its fonts in CSS and needs none of them installed.
    fonts: Option<FontSet>,
    launch: Launch,
    /// Target headings read for the design model; keeps the files read.
    model_docs: model::Docs,
    /// The design model, loaded by the first `model` fence of any target.
    model: OnceLock<Result<puzzle_model::Loaded, Diagnostics>>,
    /// Whether a failed model load was reported in full by a fence.
    model_failure_reported: AtomicBool,
}

impl Shared {
    fn load(
        workspace: &Workspace,
        target: &Target,
        formats: Formats,
    ) -> Result<Shared, Diagnostics> {
        let profile = &target.profile;
        let theme = puzzle_theme::resolve(&profile.theme.id, &workspace.root)?;
        let fonts = if formats.pdf {
            let families = inputs::font_families(profile, &theme).all();
            Some(FontSet::load(&theme, &profile.fonts.dirs, &families)?)
        } else {
            None
        };
        Ok(Shared {
            theme,
            fonts,
            launch: Launch::detect(&workspace.tools.drawio),
            model_docs: model::Docs::new(workspace),
            model: OnceLock::new(),
            model_failure_reported: AtomicBool::new(false),
        })
    }
}

fn build_target(
    workspace: &Workspace,
    target: &Target,
    shared: &Shared,
    formats: Formats,
    mode: Mode,
    options: &BuildOptions,
    reporter: &dyn Reporter,
) -> TargetReport {
    reporter.event(Event::TargetStarted { id: &target.id });
    let start = Instant::now();
    let mut report = TargetReport {
        id: target.id.clone(),
        ..TargetReport::default()
    };
    run_target(
        workspace,
        target,
        shared,
        formats,
        mode,
        options,
        &mut report,
    );
    report.duration = start.elapsed();
    reporter.event(Event::TargetFinished {
        id: &target.id,
        ok: report.ok(),
        duration: report.duration,
    });
    report
}

/// Everything the output steps read.
struct Context<'a> {
    workspace: &'a Workspace,
    target: &'a Target,
    shared: &'a Shared,
    document: &'a Document,
    /// The fence outputs of the document.
    fences: &'a fences::Outcome,
    /// The options the fences were drawn with.
    dsl: &'a puzzle_dsl::Options,
    /// The colour theme of the document.
    palette: &'a puzzle_theme::ColorTheme,
    /// How headings, captions, alerts, quotes, lists, code blocks and tables are drawn.
    styles: puzzle_theme::ComponentStyles,
    /// `.puzzle/<id>`
    work: &'a Path,
    /// `.puzzle/<id>/diagrams`
    diagrams: &'a Path,
}

impl Context<'_> {
    fn roots(&self) -> Roots<'_> {
        Roots {
            target: &self.target.root,
            generated: self.diagrams,
            workspace: &self.workspace.root,
        }
    }
}

fn run_target(
    workspace: &Workspace,
    target: &Target,
    shared: &Shared,
    formats: Formats,
    mode: Mode,
    options: &BuildOptions,
    report: &mut TargetReport,
) {
    let work = workspace.root.join(".puzzle").join(&target.id);
    let diagrams = work.join("diagrams");
    if let Err(e) = fs::create_dir_all(&diagrams) {
        report
            .diagnostics
            .push(write_error(codes::E_PDF_COMPILE, &diagrams, &e));
        return;
    }

    // The assets are drawn before the document is read, in the colours of the profile. The
    // WaveDrom files are drawn again below in the document's colours, for the document.
    let palette = match inputs::color_theme(&shared.theme, &target.profile, None) {
        Ok(palette) => palette,
        Err(d) => {
            add(&mut report.diagnostics, d);
            return;
        }
    };
    let dsl = inputs::dsl_options(&shared.theme, &palette, &target.profile);
    // A style the theme does not have fails before anything is drawn.
    let styles = match inputs::component_styles(&shared.theme, &target.profile) {
        Ok(styles) => styles,
        Err(d) => {
            add(&mut report.diagnostics, d);
            return;
        }
    };
    let generated = assets::run(
        workspace,
        target,
        &assets::Tools {
            launch: &shared.launch,
            dsl: &dsl,
        },
    );
    report.inputs = generated.inputs;
    add(&mut report.diagnostics, generated.diagnostics);
    if report.diagnostics.has_errors() {
        return;
    }

    let expander = model::ModelExpander {
        workspace,
        docs: &shared.model_docs,
        model: &shared.model,
        reported: &shared.model_failure_reported,
    };
    let source = Source {
        entry: &target.entry,
        target_root: &target.root,
        workspace_root: &workspace.root,
        expand: Some(&expander),
    };
    let (wavedrom_dir, wavedrom_to) = assets::wavedrom_dir(target);
    let assembled = match puzzle_doc::assemble_redrawn(
        &source,
        Some(puzzle_doc::Redraw {
            dir: &wavedrom_dir,
            to: wavedrom_to,
        }),
    ) {
        Ok(assembled) => assembled,
        Err(d) => {
            report.inputs.extend(puzzle_doc::Expand::inputs(&expander));
            add(&mut report.diagnostics, d);
            return;
        }
    };
    report.inputs.extend(assembled.inputs.iter().cloned());
    if let Err(e) = write_atomic(&work.join("assembled.md"), assembled.text.as_bytes()) {
        report.diagnostics.push(write_error(
            codes::E_PDF_COMPILE,
            &work.join("assembled.md"),
            &e,
        ));
        return;
    }

    let document = match mode {
        Mode::Output => puzzle_doc::parse(&assembled),
        Mode::Review => puzzle_doc::parse_located(&assembled),
    };
    let document = match document {
        Ok(document) => document,
        Err(d) => {
            add(&mut report.diagnostics, d);
            return;
        }
    };
    report.title.clone_from(&document.meta().title);

    // The document's own colour theme, for the fences and both outputs.
    let palette = match inputs::color_theme(
        &shared.theme,
        &target.profile,
        document.meta().color_theme.as_deref(),
    ) {
        Ok(palette) => palette,
        Err(d) => {
            add(&mut report.diagnostics, d);
            return;
        }
    };
    let dsl = inputs::dsl_options(&shared.theme, &palette, &target.profile);
    let redrawn = assets::document_wavedrom(workspace, target, &diagrams, &dsl);
    add(&mut report.diagnostics, redrawn.diagnostics);
    if report.diagnostics.has_errors() {
        return;
    }

    let cache = workspace.root.join(".puzzle").join("cache").join("dsl");
    let src_root = target.root.join("src");
    let mut fences = fences::render(
        document.fences(),
        &fences::Env {
            src_root: &src_root,
            diagrams: &diagrams,
            cache: &cache,
            options: &dsl,
            pdf: shared.fonts.is_some(),
            html: formats.html,
        },
    );
    report.inputs.extend(fences.inputs.iter().cloned());
    add(
        &mut report.diagnostics,
        std::mem::replace(&mut fences.diagnostics, Diagnostics::new()),
    );

    let context = Context {
        workspace,
        target,
        shared,
        document: &document,
        fences: &fences,
        dsl: &dsl,
        palette: &palette,
        styles,
        work: &work,
        diagrams: &diagrams,
    };

    // Both outputs are made before either is written, so that an error in
    // one leaves the files of the other as they were.
    let pdf = shared
        .fonts
        .as_ref()
        .and_then(|fonts| make_pdf(&context, fonts, options, report));
    let html = formats.html.then(|| make_html(&context, report)).flatten();
    if report.diagnostics.has_errors() {
        return;
    }

    if let Some(pdf) = pdf {
        match write_atomic(&target.pdf, &pdf.bytes) {
            Ok(()) => {
                report.pdf = Some(target.pdf.clone());
                report.pages = Some(pdf.pages);
            }
            Err(e) => report
                .diagnostics
                .push(write_error(codes::E_PDF_COMPILE, &target.pdf, &e)),
        }
    }
    if let Some(html) = html {
        let path = match mode {
            Mode::Output => target.html.clone(),
            Mode::Review => work.join("review.html"),
        };
        match write_atomic(&path, html.as_bytes()) {
            Ok(()) => report.html = Some(path),
            Err(e) => report
                .diagnostics
                .push(write_error(codes::E_HTML_RENDER, &path, &e)),
        }
    }
}

/// The PDF, or `None` with the reasons in `report`.
fn make_pdf(
    context: &Context,
    fonts: &FontSet,
    options: &BuildOptions,
    report: &mut TargetReport,
) -> Option<puzzle_pdf::Pdf> {
    let target = context.target;
    let body = context.document.render(
        Format::Typst,
        &inputs::render_options(&target.profile, context.dsl.packet.body_width_mm),
        &context.fences.typst,
    );
    add(&mut report.diagnostics, body.diagnostics);
    if report.diagnostics.has_errors() {
        return None;
    }

    let mut template = inputs::template_inputs(
        &context.shared.theme,
        context.palette,
        context.document.meta(),
        &target.profile,
        body.toc,
    );
    template.components = context.styles;
    let job = PdfJob {
        body: &body.text,
        inputs: &template,
        theme: &context.shared.theme,
        fonts,
        roots: context.roots(),
        standard: inputs::pdf_standard(&target.profile),
        timestamp: options.timestamp,
    };

    // Written before compiling so that a diagnostic pointing into it can be
    // followed.
    let main_path = context.work.join("main.typ");
    if let Err(e) = write_atomic(&main_path, puzzle_pdf::compose(&job).as_bytes()) {
        report
            .diagnostics
            .push(write_error(codes::E_PDF_COMPILE, &main_path, &e));
        return None;
    }

    match puzzle_pdf::render(&job) {
        Ok(pdf) => {
            add(
                &mut report.diagnostics,
                remap_main(pdf.warnings.clone(), &main_path),
            );
            Some(pdf)
        }
        Err(d) => {
            add(&mut report.diagnostics, remap_main(d, &main_path));
            None
        }
    }
}

/// The HTML text, or `None` with the reasons in `report`.
fn make_html(context: &Context, report: &mut TargetReport) -> Option<String> {
    let target = context.target;
    let workspace = context.workspace;
    let body = context.document.render(
        Format::Html,
        &inputs::render_options(&target.profile, context.dsl.packet.body_width_mm),
        &context.fences.html,
    );
    add(&mut report.diagnostics, body.diagnostics);
    if report.diagnostics.has_errors() {
        return None;
    }

    // The CSS of the renderers' HTML fragments comes first, so that the
    // profile's stylesheets can override it.
    let mut stylesheets: Vec<PathBuf> = Vec::new();
    if context.fences.html_has_fragments() {
        let css = puzzle_dsl::html_stylesheet(context.dsl);
        if !css.is_empty() {
            let path = context.work.join("dsl.css");
            if let Err(e) = write_if_changed(&path, css.as_bytes()) {
                report
                    .diagnostics
                    .push(write_error(codes::E_HTML_RENDER, &path, &e));
                return None;
            }
            stylesheets.push(path);
        }
    }
    let profile_sheets: Vec<PathBuf> = target
        .profile
        .html
        .stylesheets
        .iter()
        .map(|path| workspace.root.join(path))
        .collect();
    report.inputs.extend(profile_sheets.iter().cloned());
    stylesheets.extend(profile_sheets);

    let mut template = inputs::template_inputs(
        &context.shared.theme,
        context.palette,
        context.document.meta(),
        &target.profile,
        body.toc,
    );
    template.components = context.styles;
    let job = HtmlJob {
        body: &body.text,
        inputs: &template,
        theme: &context.shared.theme,
        stylesheets: &stylesheets,
        roots: context.roots(),
    };
    match puzzle_html::render(&job) {
        Ok(html) => Some(html),
        Err(d) => {
            add(&mut report.diagnostics, d);
            None
        }
    }
}

/// Appends `from`, skipping diagnostics that are already present (the same
/// problem can be found twice by the stages).
fn add(into: &mut Diagnostics, from: Diagnostics) {
    let mut seen: HashSet<(&'static str, String, Option<puzzle_diag::Span>)> = into
        .iter()
        .map(|d| (d.code, d.message.clone(), d.span.clone()))
        .collect();
    for d in from {
        if seen.insert((d.code, d.message.clone(), d.span.clone())) {
            into.push(d);
        }
    }
}

/// Diagnostics from the Typst compiler name the virtual `main.typ`; point
/// them at the file the build kept.
fn remap_main(diagnostics: Diagnostics, main_path: &Path) -> Diagnostics {
    diagnostics
        .into_iter()
        .map(|mut d| {
            if let Some(span) = &mut d.span
                && span.file == Path::new("main.typ")
            {
                span.file = main_path.to_path_buf();
            }
            d
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_diag::Span;

    #[test]
    fn add_skips_exact_duplicates() {
        let d = || Diagnostic::new(codes::W_PDF_COMPILE, "same");
        let mut all = Diagnostics::new();
        add(&mut all, Diagnostics::from(d()));
        add(&mut all, Diagnostics::from(d()));
        add(
            &mut all,
            Diagnostics::from(d().with_span(Span {
                file: "x".into(),
                line: 1,
                column: 1,
            })),
        );
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn add_dedupes_by_code_message_and_span() {
        let batch: Diagnostics = [
            Diagnostic::new(codes::W_PDF_COMPILE, "same").with_hint("one"),
            Diagnostic::new(codes::W_PDF_COMPILE, "same").with_hint("two"),
            Diagnostic::new(codes::W_PDF_COMPILE, "other").with_hint("one"),
        ]
        .into_iter()
        .collect();
        let mut all = Diagnostics::new();
        add(&mut all, batch);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn main_typ_spans_are_pointed_at_the_kept_file() {
        let main = PathBuf::from("/w/.puzzle/a/main.typ");
        let span = |file: &str| Span {
            file: file.into(),
            line: 3,
            column: 2,
        };
        let diagnostics: Diagnostics = [
            Diagnostic::new(codes::E_PDF_COMPILE, "a").with_span(span("main.typ")),
            Diagnostic::new(codes::E_PDF_COMPILE, "b")
                .with_span(span("@puzzle/blueprint/typst/template.typ")),
            Diagnostic::new(codes::E_PDF_COMPILE, "c"),
        ]
        .into_iter()
        .collect();
        let mapped: Vec<_> = remap_main(diagnostics, &main).into_iter().collect();
        assert_eq!(mapped[0].span.as_ref().unwrap().file, main);
        assert_eq!(mapped[0].span.as_ref().unwrap().line, 3);
        assert_eq!(
            mapped[1].span.as_ref().unwrap().file,
            Path::new("@puzzle/blueprint/typst/template.typ")
        );
        assert!(mapped[2].span.is_none());
    }

    #[test]
    fn unknown_targets_are_reported_with_the_known_ones() {
        let workspace = Workspace {
            root: PathBuf::from("/w"),
            targets: Vec::new(),
            format: puzzle_config::FormatSettings {
                enabled: true,
                list_marker: puzzle_config::ListMarker::Dash,
                patterns: Vec::new(),
            },
            lint: puzzle_config::LintSettings {
                enabled: true,
                patterns: Vec::new(),
                presets: Vec::new(),
                prh: Vec::new(),
                dictionary: None,
                rules: std::collections::BTreeMap::default(),
                allow: Vec::new(),
                forbid: Vec::new(),
                overrides: Vec::new(),
            },
            preview: puzzle_config::Preview::default(),
            review: puzzle_config::ReviewSettings {
                dir: PathBuf::from("/w/.puzzle/_review"),
            },
            tools: puzzle_config::Tools::default(),
        };
        let report = build(
            &workspace,
            &["nope".to_owned()],
            Formats::default(),
            &BuildOptions::default(),
            &Silent,
        );
        assert!(report.has_errors());
        let d = report.diagnostics.iter().next().unwrap();
        assert_eq!(d.code, codes::E_TARGET_UNKNOWN);
        assert!(d.message.contains("nope"));
        assert!(report.targets.is_empty());
    }
}
