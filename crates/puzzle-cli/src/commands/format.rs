//! `puzzle format`.

use std::path::Path;
use std::process::ExitCode;

use puzzle_config::{ListMarker, Numbering, NumberingStyle, Workspace};
use puzzle_diag::{Diagnostic, Span, codes};
use puzzle_fmt::{FormatConfig, NumberMode, NumberStyle};

use super::format_order;
use super::rewrite::{self, Mode, Wording};
use crate::args::{FormatCmdArgs, SectionNumbersArg};
use crate::ctx::Ctx;
use crate::files::{select_targets, source_files, target_of};
use crate::printer::EXIT_FAILURE;

pub fn run(ctx: &Ctx, args: &FormatCmdArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };
    let selected = match select_targets(&workspace, &args.targets) {
        Ok(selected) => selected,
        Err(d) => return ctx.printer.fail(&d),
    };
    if !workspace.format.enabled {
        ctx.printer
            .info("format is disabled ([format] enabled = false)");
        return ExitCode::SUCCESS;
    }
    let only = (!args.targets.is_empty()).then_some(selected.as_slice());
    let files = match source_files(&workspace, &workspace.format.patterns, only) {
        Ok(files) => files,
        Err(d) => return ctx.printer.fail(&d),
    };

    let flag = args.section_numbers;
    let wording = Wording {
        done: "formatted",
        needs: "formatting",
        check_code: codes::E_FORMAT_CHECK,
    };
    // Sections are numbered across the files of each document, as the build
    // numbers them; the files no document includes are numbered on their own.
    let mut order = format_order::plan(&workspace, &selected, &files, flag);
    for d in &order.errors {
        ctx.printer.diagnostic(d);
    }
    let files: Vec<_> = files
        .into_iter()
        .filter(|f| !order.excluded.contains(f))
        .collect();
    let code = rewrite::run(
        &ctx.printer,
        &files,
        Mode::from_flags(args.check, args.dry_run),
        &wording,
        |path, text| {
            if let Some(numbered) = order.take(path) {
                return Ok(numbered);
            }
            let numbering = numbering_of(&workspace, path);
            let config = config_for(&workspace, numbering);
            puzzle_fmt::try_format(text, &config, number_mode(flag, numbering.enabled)).map_err(
                |e| {
                    Diagnostic::new(codes::W_FORMAT_SKIPPED, format!("not formatted: {e}"))
                        .with_span(Span {
                            file: path.to_path_buf(),
                            line: 1,
                            column: 1,
                        })
                },
            )
        },
    );
    if order.errors.is_empty() {
        code
    } else {
        ExitCode::from(EXIT_FAILURE)
    }
}

/// The settings of `puzzle_fmt` for a document with this `[numbering]`.
pub(super) fn config_for(workspace: &Workspace, numbering: Numbering) -> FormatConfig {
    FormatConfig {
        list_marker: list_marker(workspace.format.list_marker),
        numbering_depth: numbering.depth,
        numbering_style: match numbering.style {
            NumberingStyle::Dotted => NumberStyle::Dotted,
            NumberingStyle::Plain => NumberStyle::Plain,
        },
    }
}

/// The `[numbering]` of the target the file belongs to; the first target's
/// for a file outside every target; the defaults without targets.
fn numbering_of(workspace: &Workspace, file: &Path) -> Numbering {
    target_of(workspace, file)
        .or(workspace.targets.first())
        .map_or_else(Numbering::default, |t| t.profile.numbering)
}

/// `--section-numbers`, or the profile's choice when the flag is left out.
pub(super) fn number_mode(flag: Option<SectionNumbersArg>, numbering_enabled: bool) -> NumberMode {
    match (flag, numbering_enabled) {
        (Some(SectionNumbersArg::Add), _) => NumberMode::Add,
        (Some(SectionNumbersArg::Update), _) => NumberMode::Update,
        (Some(SectionNumbersArg::Remove), _) => NumberMode::Remove,
        (None, true) => NumberMode::Add,
        (None, false) => NumberMode::Keep,
    }
}

fn list_marker(marker: ListMarker) -> puzzle_fmt::ListMarker {
    match marker {
        ListMarker::Dash => puzzle_fmt::ListMarker::Dash,
        ListMarker::Star => puzzle_fmt::ListMarker::Star,
        ListMarker::Plus => puzzle_fmt::ListMarker::Plus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_wins_over_the_profile() {
        use SectionNumbersArg::*;
        assert_eq!(number_mode(None, true), NumberMode::Add);
        assert_eq!(number_mode(None, false), NumberMode::Keep);
        assert_eq!(number_mode(Some(Remove), true), NumberMode::Remove);
        assert_eq!(number_mode(Some(Update), false), NumberMode::Update);
        assert_eq!(number_mode(Some(Add), false), NumberMode::Add);
    }
}
