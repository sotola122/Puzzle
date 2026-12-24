//! `puzzle update` against a server that stands in for GitHub, with an
//! installer that writes a text file as the new `puzzle`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RELEASES: &str = "/sotola122/Puzzle/releases";

/// Serves a release `version` whose installers are `sh` and `ps1`.
fn serve(version: &'static str, sh: &'static str, ps1: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let request = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
            let path = request.split(' ').nth(1).unwrap();
            let path = path.strip_prefix(RELEASES).unwrap_or(path);
            let installer = format!("/download/v{version}/puzzle-cli-installer");
            let (head, body) = if path == "/latest" {
                let location = format!("302 Found\r\nLocation: {RELEASES}/tag/v{version}");
                (location, "")
            } else if path == format!("/tag/v{version}") {
                ("200 OK".to_owned(), "")
            } else if path == format!("{installer}.sh") {
                ("200 OK".to_owned(), sh)
            } else if path == format!("{installer}.ps1") {
                ("200 OK".to_owned(), ps1)
            } else {
                ("404 Not Found".to_owned(), "")
            };
            write!(
                stream,
                "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    base
}

const SH: &str = r#"
test "$PUZZLE_CLI_NO_MODIFY_PATH" = 1 || exit 1
printf new > "$PUZZLE_CLI_INSTALL_DIR/bin/puzzle.tmp"
mv "$PUZZLE_CLI_INSTALL_DIR/bin/puzzle.tmp" "$PUZZLE_CLI_INSTALL_DIR/bin/puzzle"
"#;
const PS1: &str = r#"
$ErrorActionPreference = "Stop"
if ($env:PUZZLE_CLI_NO_MODIFY_PATH -ne "1") { exit 1 }
[IO.File]::WriteAllText("$env:PUZZLE_CLI_INSTALL_DIR\bin\puzzle.exe", "new")
"#;

/// The test binary, where the installer would put it.
struct Installed {
    dir: tempfile::TempDir,
}

impl Installed {
    fn new() -> Self {
        // On the file system of the binary, which is too large to copy.
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let installed = Self { dir };
        fs::create_dir_all(installed.dir.path().join("bin")).unwrap();
        fs::hard_link(env!("CARGO_BIN_EXE_puzzle"), installed.puzzle()).unwrap();
        installed
    }

    fn with_receipt() -> Self {
        let installed = Self::new();
        let config = installed.config().join("puzzle-cli");
        fs::create_dir_all(&config).unwrap();
        let receipt = serde_json::json!({ "install_prefix": installed.dir.path() });
        fs::write(config.join("puzzle-cli-receipt.json"), receipt.to_string()).unwrap();
        installed
    }

    fn puzzle(&self) -> PathBuf {
        let name = format!("puzzle{}", std::env::consts::EXE_SUFFIX);
        self.dir.path().join("bin").join(name)
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join("config")
    }

    fn update(&self, base: &str, args: &[&str]) -> Output {
        self.update_with(&self.config(), base, args)
    }

    fn update_with(&self, config: &Path, base: &str, args: &[&str]) -> Output {
        Command::new(self.puzzle())
            .arg("update")
            .args(args)
            .env("XDG_CONFIG_HOME", config)
            .env("PUZZLE_CLI_INSTALLER_GITHUB_BASE_URL", base)
            .env("NO_PROXY", "127.0.0.1")
            .output()
            .unwrap()
    }

    fn is_replaced(&self) -> bool {
        fs::metadata(self.puzzle()).unwrap().len() == 3
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_newer_release_replaces_the_binary() {
    let installed = Installed::with_receipt();
    let output = installed.update(&serve("999.0.0", SH, PS1), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("puzzle is now 999.0.0"));
    assert!(installed.is_replaced());
}

#[test]
fn check_reports_a_newer_release_and_changes_nothing() {
    let installed = Installed::with_receipt();
    let output = installed.update(&serve("999.0.0", SH, PS1), &["--check"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("puzzle 999.0.0 is available"));
    assert!(stderr(&output).is_empty(), "{}", stderr(&output));
    assert!(!installed.is_replaced());
}

#[test]
fn an_older_or_equal_release_changes_nothing() {
    let installed = Installed::with_receipt();
    for version in ["0.0.1", env!("CARGO_PKG_VERSION")] {
        for args in [&[][..], &["--check"]] {
            let output = installed.update(&serve(version, SH, PS1), args);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert!(stdout(&output).contains("is the latest version"));
        }
    }
    assert!(!installed.is_replaced());
}

#[test]
fn a_binary_the_installer_did_not_put_there_is_left_alone() {
    let installed = Installed::new();
    let other = Installed::with_receipt();
    let base = serve("999.0.0", SH, PS1);
    // Without a receipt, and with the receipt of another installation.
    for config in [installed.config(), other.config()] {
        let output = installed.update_with(&config, &base, &[]);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("[E_UPDATE_UNMANAGED]"));
    }
    assert!(!installed.is_replaced());
    assert!(!other.is_replaced());
}

#[test]
fn a_failed_installer_leaves_the_binary_in_place() {
    let installed = Installed::with_receipt();
    let output = installed.update(&serve("999.0.0", "exit 3", "exit 3"), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("[E_UPDATE_FAILURE] the installer failed"));
    assert!(!installed.is_replaced());
}

#[test]
fn a_server_without_releases_is_an_error() {
    let installed = Installed::with_receipt();
    let base = serve("999.0.0", SH, PS1);
    let output = installed.update(&format!("{base}/nothing"), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("[E_UPDATE_FAILURE] cannot get "),
        "{}",
        stderr(&output)
    );
    assert!(!installed.is_replaced());
}
