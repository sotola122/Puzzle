//! `puzzle unnumber`.

use std::process::ExitCode;

use super::rewrite::{self, Mode, Wording};
use crate::args::UnnumberArgs;
use crate::ctx::Ctx;
use crate::files::{select_targets, source_files};

pub fn run(ctx: &Ctx, args: &UnnumberArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };
    let selected = match select_targets(&workspace, &args.targets) {
        Ok(selected) => selected,
        Err(d) => return ctx.printer.fail(&d),
    };
    let only = (!args.targets.is_empty()).then_some(selected.as_slice());
    let files = match source_files(&workspace, &workspace.format.patterns, only) {
        Ok(files) => files,
        Err(d) => return ctx.printer.fail(&d),
    };

    let wording = Wording {
        done: "unnumbered",
        needs: "paragraph number removal",
        check_code: puzzle_diag::codes::E_UNNUMBER_CHECK,
    };
    rewrite::run(
        &ctx.printer,
        &files,
        Mode::from_flags(args.check, args.dry_run),
        &wording,
        |_, text| Ok(puzzle_fmt::unnumber(text)),
    )
}
