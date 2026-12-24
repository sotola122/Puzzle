//! `puzzle lint`, and the lint step of `puzzle verify`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use puzzle_config::{LintPreset, LintSeverity, Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, Severity, Span, codes, slash_path};
use puzzle_lint::{BrokenHeading, Forbid, LintConfig, LintReport, Preset, RuleSetting};
use serde_json::json;

use crate::args::LintArgs;
use crate::ctx::Ctx;
use crate::external;
use crate::files::{glob_sets, read_text, select_targets, source_files, write_text};
use crate::printer::{EXIT_FAILURE, Printer};

/// What `lint_files` does besides finding problems.
#[derive(Debug, Clone, Copy, Default)]
pub struct LintOptions {
    /// Repair what can be repaired.
    pub fix: bool,
    /// Ask whether the URLs answer.
    pub external: bool,
    /// Print the findings as JSON.
    pub json: bool,
}

pub fn run(ctx: &Ctx, args: &LintArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };
    let selected = match select_targets(&workspace, &args.targets) {
        Ok(selected) => selected,
        Err(d) => return ctx.printer.fail(&d),
    };
    if !workspace.lint.enabled {
        if args.json {
            print_json(&ctx.printer, &LintReport::default());
        } else {
            ctx.printer
                .info("lint is disabled ([lint] enabled = false)");
        }
        return ExitCode::SUCCESS;
    }
    let only = (!args.targets.is_empty()).then_some(selected.as_slice());
    let files = match source_files(&workspace, &workspace.lint.patterns, only) {
        Ok(files) => files,
        Err(d) => return ctx.printer.fail(&d),
    };

    let options = LintOptions {
        fix: args.fix,
        external: args.external,
        json: args.json,
    };
    if lint_files(&ctx.printer, &workspace, &selected, &files, options) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILURE)
    }
}

/// Lints the files and prints what it finds. With `fix`, writes the repaired
/// files. Returns whether the run found nothing to fail on: no findings that
/// are errors and no error of the run itself.
pub fn lint_files(
    printer: &Printer,
    workspace: &Workspace,
    targets: &[&Target],
    files: &[PathBuf],
    options: LintOptions,
) -> bool {
    let report = match check(workspace, targets, files, options.fix, options.external) {
        Ok(report) => report,
        Err(d) => {
            printer.diagnostics(&d);
            return false;
        }
    };
    printer.diagnostics(&report.diagnostics);
    let mut ok = !report.diagnostics.has_errors();

    for file in &report.files {
        let Some(text) = &file.fixed else { continue };
        if let Err(d) = write_text(&file.path, text) {
            printer.diagnostic(&d);
            ok = false;
        }
    }
    if options.json {
        print_json(printer, &report);
    } else {
        print_text(printer, &report);
    }
    if let Some(failure) = report.failure() {
        printer.diagnostic(&failure);
        ok = false;
    }
    ok
}

fn print_text(printer: &Printer, report: &LintReport) {
    let applied = report.applied_count();
    if applied > 0 {
        printer.info(format!(
            "\u{2714} Fixed {applied} problem{}",
            if applied == 1 { "" } else { "s" }
        ));
    }
    let mut shown = report.clone();
    for file in &mut shown.files {
        file.path = PathBuf::from(printer.path(&file.path));
    }
    let findings = puzzle_lint::stylish(&shown, printer.color_out);
    if !findings.is_empty() {
        print!("{findings}");
    }
}

/// The word for a severity in JSON.
fn severity_word(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

fn print_json(printer: &Printer, report: &LintReport) {
    let found = || report.files.iter().flat_map(|f| &f.messages);
    let files: Vec<_> = report
        .files
        .iter()
        .filter(|file| !file.messages.is_empty())
        .map(|file| {
            let findings: Vec<_> = file
                .messages
                .iter()
                .map(|m| {
                    json!({
                        "line": m.line,
                        "column": m.column,
                        "severity": severity_word(m.severity),
                        "rule": m.rule,
                        "message": m.message,
                        "fixable": m.fixable,
                    })
                })
                .collect();
            json!({"path": printer.path(&file.path), "findings": findings})
        })
        .collect();
    let output = json!({
        "format": "puzzle-lint/v1",
        "files": files,
        "summary": {
            "errors": report.error_count(),
            "warnings": report.warning_count(),
            "fixable": found().filter(|m| m.fixable).count(),
            "fixed": report.applied_count(),
        },
    });
    println!("{output:#}");
}

/// Lints `files`, which belong to `targets`, and writes nothing. `external`
/// asks whether the URLs they link to answer.
pub fn check(
    workspace: &Workspace,
    targets: &[&Target],
    files: &[PathBuf],
    fix: bool,
    external: bool,
) -> Result<LintReport, Diagnostics> {
    let mut groups = config_groups(workspace, lint_config(workspace)?, files)?;
    let mut report = LintReport::default();
    if groups.iter().any(|(config, _)| config.uses("link-heading")) {
        let broken = broken_headings(workspace, targets, &mut report.diagnostics);
        for (config, _) in &mut groups {
            config.broken_headings.clone_from(&broken);
        }
    }
    if external {
        let dead = external::dead_urls(&puzzle_lint::external_urls(files))?;
        for (config, _) in &mut groups {
            config.dead_urls.clone_from(&dead);
        }
    }

    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for (config, files) in &groups {
        let part = puzzle_lint::lint(files, config, fix);
        report.files.extend(part.files);
        report.diagnostics.extend(part.diagnostics);
    }
    report.files.sort_by(|a, b| a.path.cmp(&b.path));
    // The groups share most of their settings and the targets some files.
    for d in report.diagnostics {
        if !diagnostics.contains(&d) {
            diagnostics.push(d);
        }
    }
    report.diagnostics = diagnostics.into_iter().collect();
    Ok(report)
}

/// The files by the `[[lint.overrides]]` that match them, with the settings
/// each group gets. There is one group at least, so that wrong settings show
/// without files.
fn config_groups(
    workspace: &Workspace,
    base: LintConfig,
    files: &[PathBuf],
) -> Result<Vec<(LintConfig, Vec<PathBuf>)>, Diagnostics> {
    let overrides = &workspace.lint.overrides;
    let mut globs = Vec::new();
    for entry in overrides {
        globs.push(glob_sets(&entry.files)?);
    }
    let mut groups: BTreeMap<Vec<usize>, Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        let relative = slash_path(file.strip_prefix(&workspace.root).unwrap_or(file));
        let matching = globs
            .iter()
            .enumerate()
            .filter(|(_, (include, exclude))| {
                include.is_match(&relative) && !exclude.is_match(&relative)
            })
            .map(|(n, _)| n)
            .collect();
        groups.entry(matching).or_default().push(file.clone());
    }
    if groups.is_empty() {
        return Ok(vec![(base, Vec::new())]);
    }
    groups
        .into_iter()
        .map(|(matching, files)| {
            let mut config = base.clone();
            for n in matching {
                config.override_rules(&rule_settings(&overrides[n].rules)?);
            }
            Ok((config, files))
        })
        .collect()
}

/// The links to headings that do not exist, by file. A heading can be in
/// another file of the document, so this reads the assembled targets. What is
/// wrong with a target goes to `diagnostics`; the others are still read.
fn broken_headings(
    workspace: &Workspace,
    targets: &[&Target],
    diagnostics: &mut Diagnostics,
) -> BTreeMap<PathBuf, Vec<BrokenHeading>> {
    let mut broken: BTreeMap<PathBuf, Vec<BrokenHeading>> = BTreeMap::new();
    for target in targets {
        let document = puzzle_doc::assemble_text(&puzzle_doc::Source {
            entry: &target.entry,
            target_root: &target.root,
            workspace_root: &workspace.root,
            expand: None,
        })
        .and_then(|assembled| puzzle_doc::parse(&assembled));
        let document = match document {
            Ok(document) => document,
            Err(d) => {
                diagnostics.extend(d);
                continue;
            }
        };
        for link in document.broken_links() {
            let span = link.span.unwrap_or_else(|| Span {
                file: target.entry.clone(),
                line: 1,
                column: 1,
            });
            let heading = BrokenHeading {
                id: link.id,
                suggestion: link.suggestion,
                line: span.line,
                column: span.column,
            };
            let of_file = broken.entry(span.file).or_default();
            if !of_file.contains(&heading) {
                of_file.push(heading);
            }
        }
    }
    broken
}

/// `[lint.rules]` as `puzzle-lint` takes it.
fn rule_settings(
    rules: &BTreeMap<String, puzzle_config::RuleSetting>,
) -> Result<BTreeMap<String, RuleSetting>, Diagnostics> {
    let mut out = BTreeMap::new();
    for (id, setting) in rules {
        let setting = match setting {
            puzzle_config::RuleSetting::Enabled(on) => RuleSetting::Enabled(*on),
            puzzle_config::RuleSetting::Options(table) => {
                let value = serde_json::to_value(table).map_err(|e| {
                    Diagnostics::from(Diagnostic::new(
                        codes::E_CONFIG_SCHEMA,
                        format!("[lint.rules] `{id}`: {e}"),
                    ))
                })?;
                RuleSetting::Options(value.as_object().cloned().unwrap_or_default())
            }
        };
        out.insert(id.clone(), setting);
    }
    Ok(out)
}

/// The settings of `[lint]` as `puzzle-lint` takes them.
fn lint_config(workspace: &Workspace) -> Result<LintConfig, Diagnostics> {
    let lint = &workspace.lint;
    let mut prh = lint.prh.clone();
    if let Some(dictionary) = puzzle_model::glossary_prh(&workspace.root)? {
        let path = workspace
            .root
            .join(".puzzle")
            .join("model")
            .join("glossary.prh.yml");
        if read_text(&path).ok().as_deref() != Some(dictionary.as_str()) {
            write_text(&path, &dictionary).map_err(Diagnostics::from)?;
        }
        prh.push(path);
    }
    Ok(LintConfig {
        presets: lint
            .presets
            .iter()
            .map(|preset| match preset {
                LintPreset::JaSpacing => Preset::JaSpacing,
                LintPreset::JaTechnicalWriting => Preset::JaTechnicalWriting,
                LintPreset::Links => Preset::Links,
                LintPreset::En => Preset::En,
            })
            .collect(),
        rules: rule_settings(&lint.rules)?,
        prh,
        dictionary: lint.dictionary.clone(),
        allow: lint.allow.clone(),
        forbid: lint
            .forbid
            .iter()
            .map(|entry| Forbid {
                pattern: entry.pattern.clone(),
                message: entry.message.clone(),
                severity: match entry.severity {
                    LintSeverity::Error => Severity::Error,
                    LintSeverity::Warning => Severity::Warning,
                },
            })
            .collect(),
        ..LintConfig::default()
    })
}
