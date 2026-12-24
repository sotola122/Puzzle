//! `puzzle update`: lets the installer script of the latest release put the new
//! binary in a temporary directory, and swaps it with this one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use semver::Version;
use serde_json::Value;

use crate::args::UpdateArgs;
use crate::ctx::Ctx;
use crate::external;
use crate::printer::EXIT_FAILURE;

const GITHUB: &str = "https://github.com";
const RELEASES: &str = "sotola122/Puzzle/releases";
const INSTALLER: &str = if cfg!(windows) {
    "puzzle-cli-installer.ps1"
} else {
    "puzzle-cli-installer.sh"
};
/// How the names of the files start that an update puts next to `puzzle`.
const TEMPORARY: &str = ".puzzle-update-";

pub fn run(ctx: &Ctx, args: &UpdateArgs) -> ExitCode {
    match update(ctx, args) {
        Ok(code) => code,
        Err(d) => ctx.printer.fail(&Diagnostics::from(d)),
    }
}

fn update(ctx: &Ctx, args: &UpdateArgs) -> Result<ExitCode, Diagnostic> {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|e| failure(format!("this puzzle has no version: {e}")))?;
    let base = ctx.environment.github_base_url.as_deref();
    let releases = format!("{}/{RELEASES}", base.unwrap_or(GITHUB));

    let latest = latest_version(&releases)?;
    if latest <= current {
        ctx.printer
            .info(format!("puzzle {current} is the latest version"));
        return Ok(ExitCode::SUCCESS);
    }
    if args.check {
        ctx.printer.info(format!(
            "puzzle {latest} is available; this is {current}. `puzzle update` installs it"
        ));
        return Ok(ExitCode::from(EXIT_FAILURE));
    }

    let puzzle = installed_binary(ctx.environment.install_receipt.as_deref())?;
    ctx.printer
        .info(format!("updating puzzle {current} to {latest}"));
    replace(
        &puzzle,
        &format!("{releases}/download/v{latest}/{INSTALLER}"),
    )?;
    ctx.printer.info(format!("puzzle is now {latest}"));
    Ok(ExitCode::SUCCESS)
}

/// The version `releases/latest` redirects to.
fn latest_version(releases: &str) -> Result<Version, Diagnostic> {
    let url = curl(&format!("{releases}/latest"), |curl| {
        curl.args(["--head", "--output", external::NULL_DEVICE])
            .args(["--write-out", "%{url_effective}"])
    })?;
    url.trim()
        .rsplit_once("/tag/v")
        .and_then(|(_, version)| Version::parse(version).ok())
        .ok_or_else(|| {
            failure(format!(
                "{releases}/latest leads to no release, but to {url}"
            ))
        })
}

/// Asks for `url` and returns what `curl` prints.
fn curl(url: &str, args: impl FnOnce(&mut Command) -> &mut Command) -> Result<String, Diagnostic> {
    // The script is run, so only a mirror that is itself plain `http:` may be plain.
    let proto = if url.starts_with("http:") {
        "=http,https"
    } else {
        "=https"
    };
    let mut curl = external::curl();
    curl.args(["--fail", "--max-time", "60", "--retry", "1"])
        .args(["--proto", proto, "--proto-redir", proto]);
    let output = args(&mut curl).args(["--url", url]).output().map_err(|e| {
        Diagnostic::new(codes::E_TOOL_CURL, format!("cannot run curl: {e}"))
            .with_hint("`puzzle update` gets the release with curl; install it")
    })?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(failure(format!("cannot get {url}: {}", reason.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The running binary, when it is the one the installer script put in place.
fn installed_binary(receipt: Option<&Path>) -> Result<PathBuf, Diagnostic> {
    let running = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|e| failure(format!("cannot tell where this puzzle is: {e}")))?;
    receipt
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|receipt| {
            let prefix = Path::new(receipt["install_prefix"].as_str()?);
            Some(prefix.join("bin").join(binary_name()))
        })
        .filter(|path| fs::canonicalize(path).is_ok_and(|path| path == running))
        .ok_or_else(|| {
            Diagnostic::new(
                codes::E_UPDATE_UNMANAGED,
                format!(
                    "{} was not installed by the installer script",
                    running.display()
                ),
            )
            .with_hint(
                "update it with the tool that installed it, for example `mise upgrade github:sotola122/Puzzle`",
            )
        })
}

fn binary_name() -> String {
    format!("puzzle{}", std::env::consts::EXE_SUFFIX)
}

/// `puzzle` stays as it is until the new binary is complete.
fn replace(puzzle: &Path, installer: &str) -> Result<(), Diagnostic> {
    let cannot = |e: io::Error| failure(format!("cannot replace {}: {e}", puzzle.display()));
    let bin = puzzle.with_file_name("");
    remove_leftovers(&bin).map_err(cannot)?;
    // Next to `puzzle`, so that the swap is a rename.
    let dir = tempfile::Builder::new()
        .prefix(TEMPORARY)
        .tempdir_in(&bin)
        .map_err(cannot)?;
    let script = dir.path().join(INSTALLER);
    curl(installer, |curl| curl.arg("--output").arg(&script))?;
    run_installer(&script, dir.path())?;
    swap(&dir.path().join(binary_name()), puzzle).map_err(cannot)
}

fn run_installer(script: &Path, dir: &Path) -> Result<(), Diagnostic> {
    let mut installer = if cfg!(windows) {
        let mut powershell = Command::new("powershell");
        powershell
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            // From PowerShell 7 this names modules that Windows PowerShell cannot load.
            .env_remove("PSModulePath");
        powershell
    } else {
        Command::new("sh")
    };
    // These win over the directory below, or over the release that was looked up.
    for name in [
        "PUZZLE_CLI_INSTALL_DIR",
        "CARGO_DIST_FORCE_INSTALL_DIR",
        "PUZZLE_CLI_DOWNLOAD_URL",
        "INSTALLER_DOWNLOAD_URL",
        "PUZZLE_CLI_INSTALLER_GHE_BASE_URL",
    ] {
        installer.env_remove(name);
    }
    let output = installer
        .arg(script)
        // Only the binary: no receipt and no change of `PATH`.
        .env("PUZZLE_CLI_UNMANAGED_INSTALL", dir)
        .output()
        .map_err(|e| failure(format!("cannot run the installer: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    Err(failure(format!(
        "the installer failed: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr).trim_end()
    )))
}

/// Removes what an interrupted update left, and on Windows the program that
/// the last update replaced. One that still runs stays.
fn remove_leftovers(bin: &Path) -> io::Result<()> {
    for entry in fs::read_dir(bin)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with(TEMPORARY) {
            let _ = if entry.path().is_dir() {
                fs::remove_dir_all(entry.path())
            } else {
                fs::remove_file(entry.path())
            };
        }
    }
    Ok(())
}

fn swap(new: &Path, puzzle: &Path) -> io::Result<()> {
    if !cfg!(windows) {
        return fs::rename(new, puzzle);
    }
    // Windows renames a running program, but does not overwrite or remove it.
    let old = puzzle.with_file_name(format!("{TEMPORARY}{}.old", std::process::id()));
    fs::rename(puzzle, &old)?;
    fs::rename(new, puzzle).or_else(|e| fs::rename(&old, puzzle).and(Err(e)))
}

fn failure(message: String) -> Diagnostic {
    Diagnostic::new(codes::E_UPDATE_FAILURE, message)
}
