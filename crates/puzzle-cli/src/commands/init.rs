//! `puzzle init`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::args::InitArgs;
use crate::ctx::Ctx;
use crate::files::{io_error, read_text, write_text};

const TARGETS_FILE: &str = "build-targets.toml";

pub fn run(ctx: &Ctx, args: &InitArgs) -> ExitCode {
    match init(ctx, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(d) => ctx.printer.fail(&d),
    }
}

fn init(ctx: &Ctx, args: &InitArgs) -> Result<(), Diagnostics> {
    let dir = &ctx.dir;
    if let Some(name) = &args.root {
        puzzle_config::check_target_name(name)?;
        if dir.join(TARGETS_FILE).is_file() {
            return add_document(ctx, name);
        }
    }
    let files = puzzle_config::init_files(args.root.as_deref());
    new_workspace(ctx, &files, args.force)
}

/// Writes the seed of a workspace. Without `--force`, an existing file is a
/// conflict and nothing is written.
fn new_workspace(ctx: &Ctx, files: &[(PathBuf, String)], force: bool) -> Result<(), Diagnostics> {
    if !force {
        let existing: Vec<String> = files
            .iter()
            .filter(|(rel, _)| ctx.dir.join(rel).exists())
            .map(|(rel, _)| ctx.printer.path(rel))
            .collect();
        if !existing.is_empty() {
            return Err(Diagnostic::new(
                codes::E_INIT_CONFLICT,
                format!("already exists: {}", existing.join(", ")),
            )
            .with_hint("use --force to overwrite")
            .into());
        }
    }
    for (rel, text) in files {
        write_text(&ctx.dir.join(rel), text)?;
        ctx.printer
            .info(format!("created {}", ctx.printer.path(rel)));
    }
    Ok(())
}

/// Adds the document `name` to the workspace in `ctx.dir`: its directory and
/// a target in `build-targets.toml`. The shared configuration and the other
/// documents are not touched.
fn add_document(ctx: &Ctx, name: &str) -> Result<(), Diagnostics> {
    let targets_path = ctx.dir.join(TARGETS_FILE);
    let targets = add_target_text(&targets_path, name)?;

    let document = ctx.dir.join(name);
    if !is_empty_dir_or_absent(&document)? {
        return Err(Diagnostic::new(
            codes::E_INIT_CONFLICT,
            format!("{name}/ already exists and is not empty"),
        )
        .into());
    }

    for (rel, text) in puzzle_config::init_document_files(name) {
        write_text(&ctx.dir.join(&rel), &text)?;
        ctx.printer
            .info(format!("created {}", ctx.printer.path(&rel)));
    }
    write_text(&targets_path, &targets)?;
    ctx.printer.info(format!("updated {TARGETS_FILE}"));
    Ok(())
}

fn add_target_text(path: &Path, name: &str) -> Result<String, Diagnostics> {
    let text = read_text(path)?;
    puzzle_config::add_target(&text, name)
}

fn is_empty_dir_or_absent(path: &Path) -> Result<bool, Diagnostic> {
    match std::fs::read_dir(path) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        // A file where the directory should be.
        Err(_) if path.exists() => Ok(false),
        Err(e) => Err(io_error("read", path, &e)),
    }
}
