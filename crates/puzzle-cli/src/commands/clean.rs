//! `puzzle clean`.

use std::process::ExitCode;

use crate::args::TargetsArgs;
use crate::ctx::Ctx;
use crate::printer::EXIT_FAILURE;

pub fn run(ctx: &Ctx, args: &TargetsArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };
    // Without `--target` the whole workspace is cleaned, caches included.
    let targets = (!args.targets.is_empty()).then_some(args.targets.as_slice());
    let diagnostics = puzzle_build::clean(&workspace, targets);
    ctx.printer.diagnostics(&diagnostics);
    if diagnostics.has_errors() {
        ExitCode::from(EXIT_FAILURE)
    } else {
        ctx.printer.info("cleaned");
        ExitCode::SUCCESS
    }
}
