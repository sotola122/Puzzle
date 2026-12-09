//! `puzzle watch`.

use std::process::ExitCode;

use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::args::WatchArgs;
use crate::ctx::Ctx;
use crate::files::select_targets;

pub fn run(ctx: &Ctx, args: &WatchArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };

    let target = match pick_target(&workspace, args.target.as_deref()) {
        Ok(id) => id,
        Err(d) => return ctx.printer.fail(&d),
    };
    let port = args.port.unwrap_or(workspace.preview.port);

    match puzzle_preview::serve(workspace.root.clone(), ctx.config_env(), target, port) {
        Ok(()) => ExitCode::SUCCESS,
        Err(d) => ctx.printer.fail(&d),
    }
}

/// `--target`, which may be left out only when the workspace has one enabled
/// target.
fn pick_target(
    workspace: &puzzle_config::Workspace,
    requested: Option<&str>,
) -> Result<String, Diagnostics> {
    match requested {
        Some(id) => {
            let selected = select_targets(workspace, &[id.to_owned()])?;
            Ok(selected[0].id.clone())
        }
        None => match workspace.targets.as_slice() {
            [only] => Ok(only.id.clone()),
            targets => {
                let ids: Vec<&str> = targets.iter().map(|t| t.id.as_str()).collect();
                Err(Diagnostic::new(
                    codes::E_USAGE,
                    "watch needs --target when the workspace does not have exactly one enabled target",
                )
                .with_hint(format!("enabled targets: {}", ids.join(", ")))
                .into())
            }
        },
    }
}
