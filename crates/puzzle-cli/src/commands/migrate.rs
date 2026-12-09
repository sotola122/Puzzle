//! `puzzle migrate`.

use std::process::ExitCode;

use puzzle_diag::Diagnostics;

use crate::args::MigrateArgs;
use crate::ctx::Ctx;
use crate::files::write_text;

pub fn run(ctx: &Ctx, args: &MigrateArgs) -> ExitCode {
    let migration = match puzzle_config::migrate(&ctx.dir) {
        Ok(migration) => migration,
        Err(d) => return ctx.printer.fail(&d),
    };
    let printer = &ctx.printer;

    if args.dry_run {
        for (rel, text) in &migration.writes {
            printer.info(format!("--- {} ---", printer.path(rel)));
            printer.info(text.trim_end_matches('\n'));
        }
    } else {
        let mut errors = Diagnostics::new();
        for (rel, text) in &migration.writes {
            match write_text(&ctx.dir.join(rel), text) {
                Ok(()) => printer.info(format!("wrote {}", printer.path(rel))),
                Err(d) => errors.push(d),
            }
        }
        if !errors.is_empty() {
            return printer.fail(&errors);
        }
    }

    for note in &migration.notes {
        // A note that stands for a warning starts with its code.
        if note.starts_with('[') {
            if !printer.quiet {
                eprintln!("{note}");
            }
        } else {
            printer.info(format!("note: {note}"));
        }
    }
    if args.dry_run {
        printer.info("dry run: nothing was written");
    }
    ExitCode::SUCCESS
}
