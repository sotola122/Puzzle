//! `puzzle watch`.

use std::process::ExitCode;

use crate::args::WatchArgs;
use crate::ctx::Ctx;
use crate::files::pick_target;

pub fn run(ctx: &Ctx, args: &WatchArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };

    let target = match pick_target(&workspace, args.target.as_deref(), "watch") {
        Ok(id) => id,
        Err(d) => return ctx.printer.fail(&d),
    };
    let port = args.port.unwrap_or(workspace.preview.port);

    match puzzle_preview::serve(workspace.root.clone(), ctx.config_env(), target, port) {
        Ok(()) => ExitCode::SUCCESS,
        Err(d) => ctx.printer.fail(&d),
    }
}
