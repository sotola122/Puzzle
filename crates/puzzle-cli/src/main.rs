//! The `puzzle` binary: argument parsing and output only.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "this crate is the only place that writes to the terminal"
)]

mod args;
mod commands;
mod ctx;
mod display;
mod files;
mod printer;

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use clap::error::ErrorKind;
use puzzle_diag::{Diagnostics, codes};

use args::{Cli, Command};
use ctx::{Ctx, Environment, parse_epoch};
use printer::{EXIT_USAGE, Printer};

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return usage_exit(&error),
    };
    run(cli, Environment::from_process())
}

/// Prints a clap error, or help and version text, and returns the exit code.
fn usage_exit(error: &clap::Error) -> ExitCode {
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            print!("{error}");
            ExitCode::SUCCESS
        }
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            eprint!("{error}");
            ExitCode::from(EXIT_USAGE)
        }
        _ => {
            let text = error.to_string();
            let text = match text.strip_prefix("error: ") {
                Some(rest) => format!("[{}] {rest}", codes::E_USAGE),
                None => text,
            };
            eprint!("{text}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}

fn run(cli: Cli, environment: Environment) -> ExitCode {
    let color = |is_terminal| display::use_color(cli.color, environment.no_color, is_terminal);
    let dir = cli.cwd.clone().unwrap_or_else(|| PathBuf::from("."));
    let base = std::path::absolute(&dir).unwrap_or_else(|_| PathBuf::from("."));
    let printer = Printer {
        base,
        color_err: color(std::io::stderr().is_terminal()),
        color_out: color(std::io::stdout().is_terminal()),
        quiet: cli.quiet,
    };

    let epoch = match parse_epoch(environment.source_date_epoch.as_deref()) {
        Ok(epoch) => epoch,
        Err(d) => return printer.fail(&Diagnostics::from(d)),
    };

    let ctx = Ctx {
        dir,
        printer,
        environment,
        epoch,
        verbose: cli.verbose,
    };
    dispatch(&ctx, cli.command)
}

fn dispatch(ctx: &Ctx, command: Command) -> ExitCode {
    match command {
        Command::Init(args) => commands::init::run(ctx, &args),
        Command::Migrate(args) => commands::migrate::run(ctx, &args),
        Command::Build(args) => commands::build::run(ctx, &args),
        Command::Assets(args) => commands::assets::run(ctx, &args),
        Command::Clean(args) => commands::clean::run(ctx, &args),
        Command::Watch(args) => commands::watch::run(ctx, &args),
        Command::Verify(args) => commands::verify::run(ctx, &args),
        Command::Format(args) => commands::format::run(ctx, &args),
        Command::Unnumber(args) => commands::unnumber::run(ctx, &args),
        Command::Lint(args) => commands::lint::run(ctx, &args),
        Command::Theme(args) => commands::theme::run(ctx, &args),
        Command::Schema(args) => commands::schema::run(&args),
    }
}
