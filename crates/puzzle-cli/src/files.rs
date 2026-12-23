//! Choosing targets and source files.

use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use walkdir::WalkDir;

/// The targets named by `--target`, or every enabled target when none is named.
pub fn select_targets<'a>(
    workspace: &'a Workspace,
    names: &[String],
) -> Result<Vec<&'a Target>, Diagnostics> {
    if names.is_empty() {
        return Ok(workspace.targets.iter().collect());
    }
    let known: Vec<&str> = workspace.targets.iter().map(|t| t.id.as_str()).collect();
    let unknown: Diagnostics = names
        .iter()
        .filter(|name| !known.contains(&name.as_str()))
        .map(|name| {
            Diagnostic::new(codes::E_TARGET_UNKNOWN, format!("unknown target `{name}`"))
                .with_hint(format!("enabled targets: {}", known.join(", ")))
        })
        .collect();
    if !unknown.is_empty() {
        return Err(unknown);
    }
    Ok(workspace
        .targets
        .iter()
        .filter(|t| names.contains(&t.id))
        .collect())
}

/// `--target` of `command`, which may be left out only when the workspace has one
/// enabled target.
pub fn pick_target(
    workspace: &Workspace,
    requested: Option<&str>,
    command: &str,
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
                    format!(
                        "{command} needs --target when the workspace does not have exactly one enabled target"
                    ),
                )
                .with_hint(format!("enabled targets: {}", ids.join(", ")))
                .into())
            }
        },
    }
}

/// Directories that never hold sources.
const SKIPPED_DIRS: [&str; 3] = [".git", ".puzzle", "node_modules"];

/// The files below the workspace root that match `patterns` (globs relative
/// to the root, `/`-separated; a leading `!` excludes). With `only`, files
/// outside those targets' roots are left out. Sorted.
pub fn source_files(
    workspace: &Workspace,
    patterns: &[String],
    only: Option<&[&Target]>,
) -> Result<Vec<PathBuf>, Diagnostics> {
    let (include, exclude) = glob_sets(patterns)?;
    let mut files = Vec::new();
    let walker = WalkDir::new(&workspace.root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || !entry.file_type().is_dir()
                || !SKIPPED_DIRS.contains(&entry.file_name().to_string_lossy().as_ref())
        });
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(&workspace.root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if !include.is_match(&relative) || exclude.is_match(&relative) {
            continue;
        }
        let path = entry.into_path();
        if only.is_some_and(|targets| !targets.iter().any(|t| path.starts_with(&t.root))) {
            continue;
        }
        files.push(path);
    }
    files.sort();
    Ok(files)
}

/// The globs of `patterns` that include and the ones (`!`) that exclude.
pub fn glob_sets(patterns: &[String]) -> Result<(GlobSet, GlobSet), Diagnostics> {
    let mut include = GlobSetBuilder::new();
    let mut exclude = GlobSetBuilder::new();
    let mut errors = Diagnostics::new();
    for pattern in patterns {
        let (builder, text) = match pattern.strip_prefix('!') {
            Some(rest) => (&mut exclude, rest),
            None => (&mut include, pattern.as_str()),
        };
        let text = text.strip_prefix("./").unwrap_or(text);
        match GlobBuilder::new(text).literal_separator(true).build() {
            Ok(glob) => {
                builder.add(glob);
            }
            Err(e) => errors.push(Diagnostic::new(
                codes::E_CONFIG_SCHEMA,
                format!("invalid glob pattern `{pattern}`: {e}"),
            )),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let build = |b: GlobSetBuilder| {
        b.build().map_err(|e| {
            Diagnostics::from(Diagnostic::new(
                codes::E_CONFIG_SCHEMA,
                format!("invalid glob patterns: {e}"),
            ))
        })
    };
    Ok((build(include)?, build(exclude)?))
}

/// The target a file belongs to: the one whose root holds it.
pub fn target_of<'a>(workspace: &'a Workspace, file: &Path) -> Option<&'a Target> {
    workspace.targets.iter().find(|t| file.starts_with(&t.root))
}

/// Reads a file, naming it in the diagnostic when that fails.
pub fn read_text(path: &Path) -> Result<String, Diagnostic> {
    std::fs::read_to_string(path).map_err(|e| io_error("read", path, &e))
}

/// Writes a file, creating its directory first.
pub fn write_text(path: &Path, text: &str) -> Result<(), Diagnostic> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| io_error("create the directory of", path, &e))?;
    }
    std::fs::write(path, text).map_err(|e| io_error("write", path, &e))
}

pub fn io_error(action: &str, path: &Path, error: &std::io::Error) -> Diagnostic {
    Diagnostic::new(
        puzzle_diag::codes::E_IO,
        format!("cannot {action} {}: {error}", path.display()),
    )
}
