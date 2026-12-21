//! `puzzle lint`, and the lint step of `puzzle verify`.

use std::path::PathBuf;
use std::process::ExitCode;

use puzzle_config::{LintPreset, Workspace};
use puzzle_diag::{Diagnostics, codes};
use puzzle_lint::{LintConfig, Preset, RuleSetting};

use crate::args::LintArgs;
use crate::ctx::Ctx;
use crate::files::{read_text, select_targets, source_files, write_text};
use crate::printer::{EXIT_FAILURE, Printer};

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
        ctx.printer
            .info("lint is disabled ([lint] enabled = false)");
        return ExitCode::SUCCESS;
    }
    let only = (!args.targets.is_empty()).then_some(selected.as_slice());
    let files = match source_files(&workspace, &workspace.lint.patterns, only) {
        Ok(files) => files,
        Err(d) => return ctx.printer.fail(&d),
    };

    if lint_files(&ctx.printer, &workspace, &files, args.fix) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILURE)
    }
}

/// Lints the files and prints what it finds. With `fix`, writes the repaired
/// files. Returns whether the run found nothing to fail on: no findings left
/// and no error.
pub fn lint_files(printer: &Printer, workspace: &Workspace, files: &[PathBuf], fix: bool) -> bool {
    let config = match lint_config(workspace) {
        Ok(config) => config,
        Err(d) => {
            printer.diagnostics(&d);
            return false;
        }
    };
    let mut report = puzzle_lint::lint(files, &config, fix);
    printer.diagnostics(&report.diagnostics);
    let mut ok = !report.diagnostics.has_errors();

    if fix {
        for file in &report.files {
            let Some(text) = &file.fixed else { continue };
            if let Err(d) = write_text(&file.path, text) {
                printer.diagnostic(&d);
                ok = false;
            }
        }
        let applied = report.applied_count();
        if applied > 0 {
            printer.info(format!(
                "\u{2714} Fixed {applied} problem{}",
                if applied == 1 { "" } else { "s" }
            ));
        }
    }
    for file in &mut report.files {
        file.path = PathBuf::from(printer.path(&file.path));
    }
    let findings = puzzle_lint::stylish(&report, printer.color_out);
    if !findings.is_empty() {
        print!("{findings}");
    }
    if let Some(failure) = report.failure() {
        printer.diagnostic(&failure);
        ok = false;
    }
    ok
}

/// The settings of `[lint]` as `puzzle-lint` takes them.
fn lint_config(workspace: &Workspace) -> Result<LintConfig, Diagnostics> {
    let lint = &workspace.lint;
    let mut rules = std::collections::BTreeMap::new();
    for (id, setting) in &lint.rules {
        let setting = match setting {
            puzzle_config::RuleSetting::Enabled(on) => RuleSetting::Enabled(*on),
            puzzle_config::RuleSetting::Options(table) => {
                let value = serde_json::to_value(table).map_err(|e| {
                    Diagnostics::from(puzzle_diag::Diagnostic::new(
                        codes::E_CONFIG_SCHEMA,
                        format!("[lint.rules] `{id}`: {e}"),
                    ))
                })?;
                RuleSetting::Options(value.as_object().cloned().unwrap_or_default())
            }
        };
        rules.insert(id.clone(), setting);
    }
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
            })
            .collect(),
        rules,
        prh,
        dictionary: lint.dictionary.clone(),
    })
}
