//! `puzzle verify`: lint when `[verify] lint` asks for it, build the PDF and
//! check it.

use std::process::ExitCode;

use puzzle_build::{BuildOptions, Formats, Silent};

use super::build::print_report;
use super::lint::{LintOptions, lint_files};
use crate::args::TargetsArgs;
use crate::ctx::Ctx;
use crate::files::{select_targets, source_files};
use crate::printer::EXIT_FAILURE;

pub fn run(ctx: &Ctx, args: &TargetsArgs) -> ExitCode {
    let printer = &ctx.printer;
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return printer.fail(&d),
    };
    let selected = match select_targets(&workspace, &args.targets) {
        Ok(selected) => selected,
        Err(d) => return printer.fail(&d),
    };

    // The shared `[lint]` settings apply to the sources of the targets that
    // ask for the lint.
    let linted: Vec<_> = selected
        .iter()
        .copied()
        .filter(|t| t.profile.verify.lint)
        .collect();
    if workspace.lint.enabled && !linted.is_empty() {
        let files = match source_files(&workspace, &workspace.lint.patterns, Some(&linted)) {
            Ok(files) => files,
            Err(d) => return printer.fail(&d),
        };
        if !lint_files(printer, &workspace, &linted, &files, LintOptions::default()) {
            return ExitCode::from(EXIT_FAILURE);
        }
    }

    let ids: Vec<String> = selected.iter().map(|t| t.id.clone()).collect();
    let report = puzzle_build::build(
        &workspace,
        &ids,
        Formats::default(),
        &BuildOptions {
            timestamp: ctx.epoch,
        },
        &Silent,
    );
    print_report(printer, &report);
    let mut failed = report.has_errors();

    for target in &report.targets {
        let Some(pdf) = target.pdf.as_deref().filter(|_| target.ok()) else {
            continue;
        };
        printer.info(format!("{}: verifying {}", target.id, printer.path(pdf)));
        let verdict = puzzle_verify::verify(pdf, &target.title);
        for check in &verdict.checks {
            let state = if check.ok { "pass" } else { "FAIL" };
            printer.info(format!("  {state} {}: {}", check.name, check.detail));
        }
        if !verdict.ok() {
            failed = true;
            printer.diagnostics(&verdict.diagnostics());
        }
    }

    if failed {
        ExitCode::from(EXIT_FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}
