//! `puzzle update`: runs the installer script of the latest release again, for
//! the place this binary is in.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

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

    let prefix = install_prefix(ctx.environment.install_receipt.as_deref())?;
    let dir = tempfile::tempdir()
        .map_err(|e| failure(format!("cannot make a temporary directory: {e}")))?;
    let script = dir.path().join(INSTALLER);
    let url = format!("{releases}/download/v{latest}/{INSTALLER}");
    curl(&url, |curl| curl.arg("--output").arg(&script))?;

    ctx.printer
        .info(format!("updating puzzle {current} to {latest}"));
    install(&script, &prefix, ctx.printer.quiet)?;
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

/// The directory the installer put `bin/puzzle` in, when that is the binary
/// that is running.
fn install_prefix(receipt: Option<&Path>) -> Result<PathBuf, Diagnostic> {
    let running = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|e| failure(format!("cannot tell where this puzzle is: {e}")))?;
    receipt
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|receipt| receipt["install_prefix"].as_str().map(PathBuf::from))
        .filter(|prefix| fs::canonicalize(binary(prefix)).is_ok_and(|path| path == running))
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

fn binary(prefix: &Path) -> PathBuf {
    prefix
        .join("bin")
        .join(format!("puzzle{}", std::env::consts::EXE_SUFFIX))
}

fn install(script: &Path, prefix: &Path, quiet: bool) -> Result<(), Diagnostic> {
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
    installer
        .arg(script)
        .env("PUZZLE_CLI_INSTALL_DIR", prefix)
        // The first installation has done it, or was told not to.
        .env("PUZZLE_CLI_NO_MODIFY_PATH", "1");
    if quiet {
        installer
            .env("PUZZLE_CLI_PRINT_QUIET", "1")
            .stdout(Stdio::null());
    }

    let puzzle = binary(prefix);
    let aside = MovedAside::new(&puzzle)
        .map_err(|e| failure(format!("cannot replace {}: {e}", puzzle.display())))?;
    let error = match installer.status() {
        Ok(status) if status.success() => return Ok(()),
        Ok(status) => failure(format!("the installer failed: {status}")),
        Err(e) => failure(format!("cannot run the installer: {e}")),
    };
    aside
        .restore()
        .map_err(|e| failure(format!("cannot put {} back: {e}", puzzle.display())))?;
    Err(error)
}

/// Windows does not let a running program be overwritten, but it can be
/// renamed. The old file stays until the next update, because it cannot be
/// removed while it runs.
struct MovedAside<'a>(Option<(&'a Path, PathBuf)>);

impl<'a> MovedAside<'a> {
    fn new(puzzle: &'a Path) -> io::Result<Self> {
        if !cfg!(windows) {
            return Ok(Self(None));
        }
        let old = puzzle.with_extension("exe.old");
        fs::rename(puzzle, &old)?;
        Ok(Self(Some((puzzle, old))))
    }

    fn restore(self) -> io::Result<()> {
        self.0
            .map_or(Ok(()), |(puzzle, old)| fs::rename(old, puzzle))
    }
}

fn failure(message: String) -> Diagnostic {
    Diagnostic::new(codes::E_UPDATE_FAILURE, message)
}
