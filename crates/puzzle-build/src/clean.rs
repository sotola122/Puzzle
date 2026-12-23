//! `clean`: removes what a build generated.

use std::fs;
use std::io;
use std::path::Path;

use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::assets::generated_dir;

/// Removes the generated files.
///
/// With `targets`, for each named target: its `.puzzle/<id>/`, its PDF and
/// HTML, and `<root>/assets/generated/`. With `None`, those of every enabled
/// target and the whole `.puzzle/` directory, caches included. The comments of
/// `puzzle review` stay: no build can make them again. An empty list is
/// `None`, like in `build`.
///
/// Missing files are not an error. An output's directory is removed too when
/// that leaves it empty (`dist/<id>/`), unless it is the workspace root.
pub fn clean(workspace: &Workspace, targets: Option<&[String]>) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    let names = targets.filter(|names| !names.is_empty());
    let selected = match crate::select(workspace, names.unwrap_or(&[])) {
        Ok(selected) => selected,
        Err(d) => return d,
    };
    let puzzle = workspace.root.join(".puzzle");
    for target in selected {
        remove_target(workspace, target, &mut diagnostics);
    }
    if names.is_none() {
        remove_work(&puzzle, &workspace.review.dir, &mut diagnostics);
    }
    diagnostics
}

/// Removes what is in `.puzzle/` except the review comments, and then the
/// directory when that leaves it empty.
fn remove_work(puzzle: &Path, comments: &Path, diagnostics: &mut Diagnostics) {
    let Ok(entries) = fs::read_dir(puzzle) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        // The lock files of the comments are always in `_review`.
        if path.file_name() != Some("_review".as_ref()) && !comments.starts_with(&path) {
            remove(&path, diagnostics);
        }
    }
    let _ = fs::remove_dir(puzzle);
}

fn remove_target(workspace: &Workspace, target: &Target, diagnostics: &mut Diagnostics) {
    remove(
        &workspace.root.join(".puzzle").join(&target.id),
        diagnostics,
    );
    remove(&generated_dir(target), diagnostics);
    for output in [&target.pdf, &target.html] {
        remove(output, diagnostics);
        if let Some(parent) = output.parent()
            && parent != workspace.root
        {
            // Fails when the directory is not empty (or already gone): both
            // are the intended outcome.
            let _ = fs::remove_dir(parent);
        }
    }
}

/// Removes a file or a directory tree; absence is fine.
fn remove(path: &Path, diagnostics: &mut Diagnostics) {
    let result = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        diagnostics.push(Diagnostic::new(
            codes::E_CLEAN_FAILURE,
            format!("cannot remove {}: {e}", path.display()),
        ));
    }
}
