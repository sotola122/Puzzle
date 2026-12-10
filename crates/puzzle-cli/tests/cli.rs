//! Process-level checks of the `puzzle` binary that do not depend on the
//! document pipeline: option parsing, exit codes and config errors.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;

fn run(args: &[&str]) -> Output {
    cargo_bin_cmd!("puzzle")
        .args(args)
        .env_remove("PUZZLE_PROFILE")
        .env_remove("SOURCE_DATE_EPOCH")
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version_prints_name_and_version() {
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output).trim(),
        format!("puzzle {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_succeeds_and_lists_build() {
    let output = run(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("build"));
}

#[test]
fn bad_arguments_exit_with_2_and_the_usage_code() {
    for args in [
        &["--bogus"][..],
        &["frobnicate"],
        &["build", "--color", "rainbow"],
        &["build", "--format", "docx"],
        &["build", "--target"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).starts_with("[E_USAGE] "),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(stdout(&output).is_empty(), "{args:?}");
    }
}

#[test]
fn no_arguments_is_a_usage_error() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_directory_without_a_workspace_fails_with_1() {
    let dir = tempfile::tempdir().unwrap();
    let output = run(&[
        "build",
        "--cwd",
        dir.path().to_str().unwrap(),
        "--color",
        "never",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("[E_WORKSPACE_NOT_FOUND]"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_version_1_profile_points_to_migrate() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("config")).unwrap();
    fs::create_dir_all(dir.path().join("docs/src")).unwrap();
    fs::write(dir.path().join("docs/src/index.md"), "# T\n").unwrap();
    fs::write(
        dir.path().join("build-targets.toml"),
        "[[targets]]\nid = \"docs\"\nroot = \"docs\"\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("config/build-profile.toml"),
        "version = \"1\"\n",
    )
    .unwrap();

    let output = run(&[
        "build",
        "--cwd",
        dir.path().to_str().unwrap(),
        "--color",
        "never",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr(&output);
    assert!(err.contains("config/build-profile.toml"), "{err}");
    assert!(err.contains("[E_CONFIG_VERSION]"), "{err}");
    assert!(err.contains("hint: run `puzzle migrate`"), "{err}");
}

#[test]
fn unknown_target_is_reported_by_id() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("config")).unwrap();
    fs::create_dir_all(dir.path().join("docs/src")).unwrap();
    fs::write(dir.path().join("docs/src/index.md"), "# T\n").unwrap();
    fs::write(
        dir.path().join("build-targets.toml"),
        "[[targets]]\nid = \"docs\"\nroot = \"docs\"\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("config/build-profile.toml"),
        "version = \"2\"\n",
    )
    .unwrap();

    let output = run(&[
        "build",
        "--cwd",
        dir.path().to_str().unwrap(),
        "--target",
        "nope",
        "--color",
        "never",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr(&output);
    assert!(
        err.contains("[E_TARGET_UNKNOWN] unknown target `nope`"),
        "{err}"
    );
    assert!(err.contains("enabled targets: docs"), "{err}");
}

#[test]
fn an_invalid_source_date_epoch_is_a_usage_error() {
    let output = cargo_bin_cmd!("puzzle")
        .args(["build", "--color", "never"])
        .env("SOURCE_DATE_EPOCH", "yesterday")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("[E_USAGE]"));
}

#[test]
fn theme_list_shows_the_component_styles_in_groups_and_theme_show_the_design_defaults() {
    let out = stdout(&run(&["theme", "list"]));
    for heading in ["alert styles", "code styles", "table styles"] {
        assert!(out.contains(heading), "{out}");
    }
    for name in ["minimal", "dark", "zebra"] {
        assert!(out.contains(&format!("  {name}  ")), "{out}");
    }
    let shown = stdout(&run(&["theme", "show", "datasheet"]));
    assert!(shown.contains("default alert style: strip"), "{shown}");
    assert!(shown.contains("default code style: bar"), "{shown}");
    assert!(shown.contains("default table style: zebra"), "{shown}");
}

#[test]
fn theme_use_writes_component_styles_and_refuses_unknown_ones() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("config")).unwrap();
    let profile = dir.path().join("config/build-profile.toml");
    fs::write(&profile, "version = \"2\"\n").unwrap();
    let cwd = dir.path().to_str().unwrap();

    let out = run(&["--cwd", cwd, "theme", "use", "--alert", "fancy"]);
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(err.contains("E_THEME_STYLE_UNKNOWN"), "{err}");
    assert!(err.contains("bar, box, strip"), "{err}");
    assert_eq!(fs::read_to_string(&profile).unwrap(), "version = \"2\"\n");

    let out = run(&[
        "--cwd", cwd, "theme", "use", "--alert", "card", "--code", "dark", "--table", "band",
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = fs::read_to_string(&profile).unwrap();
    for want in [
        "[theme.alert]\nstyle = \"card\"",
        "[theme.code]\nstyle = \"dark\"",
        "[theme.table]\nstyle = \"band\"",
    ] {
        assert!(text.contains(want), "{text}");
    }
}
