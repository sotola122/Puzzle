//! `puzzle build`.

use std::process::ExitCode;

use puzzle_build::{BuildOptions, BuildReport, Event, Formats, Reporter};

use crate::args::{BuildArgs, FormatArg};
use crate::ctx::Ctx;
use crate::printer::{EXIT_FAILURE, Printer};

pub fn run(ctx: &Ctx, args: &BuildArgs) -> ExitCode {
    let workspace = match ctx.load() {
        Ok(workspace) => workspace,
        Err(d) => return ctx.printer.fail(&d),
    };

    let formats = match args.format {
        FormatArg::Pdf => Formats {
            pdf: true,
            html: false,
        },
        FormatArg::Html => Formats {
            pdf: false,
            html: true,
        },
        FormatArg::All => Formats {
            pdf: true,
            html: true,
        },
    };
    let reporter = Progress {
        printer: &ctx.printer,
        verbose: ctx.verbose,
    };
    let report = puzzle_build::build(
        &workspace,
        &args.targets,
        formats,
        &BuildOptions {
            timestamp: ctx.epoch,
        },
        &reporter,
    );

    print_report(&ctx.printer, &report);
    if report.has_errors() {
        ExitCode::from(EXIT_FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

/// Diagnostics of every target, then the output paths.
pub fn print_report(printer: &Printer, report: &BuildReport) {
    for target in &report.targets {
        printer.diagnostics(&target.diagnostics);
        if let Some(pdf) = &target.pdf {
            let pages = target
                .pages
                .map_or(String::new(), |n| format!(" ({n} pages)"));
            printer.info(format!("{}: {}{pages}", target.id, printer.path(pdf)));
        }
        if let Some(html) = &target.html {
            printer.info(format!("{}: {}", target.id, printer.path(html)));
        }
    }
    printer.diagnostics(&report.diagnostics);
}

/// Progress lines under `-v`.
pub struct Progress<'a> {
    pub printer: &'a Printer,
    pub verbose: u8,
}

impl Reporter for Progress<'_> {
    fn event(&self, event: Event) {
        if self.verbose == 0 || self.printer.quiet {
            return;
        }
        match event {
            Event::TargetStarted { id } => eprintln!("building {id}"),
            Event::TargetFinished { id, ok, duration } => {
                let state = if ok { "built" } else { "failed" };
                eprintln!("{state} {id} in {} ms", duration.as_millis());
            }
        }
    }
}
