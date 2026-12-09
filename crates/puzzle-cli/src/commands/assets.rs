//! `puzzle assets`.

use std::process::ExitCode;

use super::build::Progress;
use crate::args::TargetsArgs;
use crate::ctx::Ctx;
use crate::printer::EXIT_FAILURE;

pub fn run(ctx: &Ctx, args: &TargetsArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };
    let reporter = Progress {
        printer: &ctx.printer,
        verbose: ctx.verbose,
    };
    let diagnostics = puzzle_build::assets(&workspace, &args.targets, &reporter);
    ctx.printer.diagnostics(&diagnostics);
    if diagnostics.has_errors() {
        ExitCode::from(EXIT_FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}
