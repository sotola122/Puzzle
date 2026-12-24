//! `puzzle --skill`: the skill and its reference pages, as a user runs it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::path::Path;
use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const TOPICS: [&str; 10] = [
    "getting-started",
    "writing",
    "diagrams",
    "configuration",
    "commands",
    "themes",
    "lint",
    "review",
    "model",
    "migrating",
];

fn run_in(dir: &Path, args: &[&str]) -> Output {
    cargo_bin_cmd!("puzzle")
        .current_dir(dir)
        .args(args)
        .env_remove("PUZZLE_PROFILE")
        .env_remove("PUZZLE_DRAWIO")
        .env_remove("SOURCE_DATE_EPOCH")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn skill() -> String {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["--skill"]);
    assert_eq!(output.status.code(), Some(0));
    text(&output.stdout)
}

#[test]
fn the_skill_prints_anywhere_with_its_version_and_nothing_on_stderr() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["--skill"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stderr), "");
    let skill = text(&output.stdout);
    assert!(skill.starts_with("---\nname: puzzle\ndescription: "));
    assert!(skill.contains(&format!("Written by puzzle {VERSION}.")));
    assert!(!skill.contains("{{version}}"));

    let version = run_in(dir.path(), &["--version"]);
    assert_eq!(text(&version.stdout).trim(), format!("puzzle {VERSION}"));
}

#[test]
fn the_skill_snapshot() {
    insta::assert_snapshot!(skill().replace(VERSION, "[version]"));
}

#[test]
fn every_topic_prints_an_adapted_page() {
    let dir = tempfile::tempdir().unwrap();
    for topic in TOPICS {
        let output = run_in(dir.path(), &["--skill", topic]);
        assert_eq!(output.status.code(), Some(0), "{topic}");
        assert_eq!(text(&output.stderr), "", "{topic}");
        let page = text(&output.stdout);
        assert!(page.starts_with("# "), "{topic}");
        assert!(!page.contains("docs/images"), "{topic}");
        assert!(!page.contains("](images/"), "{topic}");
    }
    let page = text(&run_in(dir.path(), &["--skill", "getting-started"]).stdout);
    assert!(
        page.contains("(`puzzle --skill writing`)"),
        "links to other pages become pointers"
    );
}

#[test]
fn an_unknown_topic_is_a_usage_error_that_lists_the_topics() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["--skill", "nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    let stderr = text(&output.stderr);
    assert!(stderr.starts_with("[E_USAGE] "), "{stderr}");
    for topic in TOPICS {
        assert!(stderr.contains(topic), "{topic} in {stderr}");
    }
}

#[test]
fn the_skill_cannot_be_combined_with_a_subcommand() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["--skill", "diagrams", "build"][..],
        &["--skill", "--quiet", "lint"],
        &["build", "--skill"],
    ] {
        let output = run_in(dir.path(), args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&output.stdout), "", "{args:?}");
        assert!(text(&output.stderr).starts_with("[E_USAGE] "), "{args:?}");
    }
}

#[test]
fn a_global_option_alone_is_still_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["--quiet"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).starts_with("[E_USAGE] "));
}

#[test]
fn help_lists_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["--help"]);
    let help = text(&output.stdout);
    assert!(help.contains("--skill"), "{help}");
    assert!(help.contains("puzzle --skill [TOPIC]"), "{help}");
}

#[test]
fn the_workspace_files_the_skill_names_are_what_init_creates() {
    let skill = skill();
    let orient = skill
        .split("## Orient")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run_in(dir.path(), &["init"]).status.code(), Some(0));
    let mut checked = 0;
    for line in orient.lines().filter(|line| line.starts_with("- `")) {
        let path = line.split('`').nth(1).unwrap();
        if path.contains("generated") {
            continue;
        }
        let path = path.replace("<root>", "docs");
        assert!(
            dir.path().join(&path).exists(),
            "{path} after `puzzle init`"
        );
        checked += 1;
    }
    assert!(checked >= 3, "only {checked} paths found");
}
