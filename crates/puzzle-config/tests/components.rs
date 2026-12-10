//! The component styles in the profile and in overlays.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

use std::fs;

use puzzle_config::{ComponentEdit, Env, SchemaKind, load, schema, set_components};

fn workspace(profile: &str, overlay: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("config/profiles")).unwrap();
    fs::create_dir_all(root.join("a/src")).unwrap();
    fs::write(root.join("a/src/index.md"), "# A\n").unwrap();
    fs::write(
        root.join("build-targets.toml"),
        "[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/profiles/a.toml\"\n",
    )
    .unwrap();
    fs::write(root.join("config/build-profile.toml"), profile).unwrap();
    fs::write(root.join("config/profiles/a.toml"), overlay.unwrap_or("")).unwrap();
    dir
}

#[test]
fn an_overlay_changes_one_key_of_a_component_and_keeps_the_others() {
    let dir = workspace(
        "version = \"2\"\n[theme.code]\nstyle = \"bar\"\nline-numbers = true\n[theme.alert]\nstyle = \"box\"\n",
        Some("[theme.code]\nstyle = \"dark\"\n[theme.table]\nstyle = \"zebra\"\n"),
    );
    let theme = load(dir.path(), &Env::default()).unwrap().targets[0]
        .profile
        .theme
        .clone();
    assert_eq!(theme.code.style.as_deref(), Some("dark"));
    // Written in the profile only: kept.
    assert_eq!(theme.code.line_numbers, Some(true));
    assert_eq!(theme.alert.style.as_deref(), Some("box"));
    assert_eq!(theme.table.style.as_deref(), Some("zebra"));
}

#[test]
fn an_overlay_may_not_change_the_design() {
    let dir = workspace(
        "version = \"2\"\n",
        Some("[theme]\nid = \"@puzzle/formal\"\n"),
    );
    let err = load(dir.path(), &Env::default()).unwrap_err();
    let d = err.iter().next().unwrap();
    assert!(d.message.contains("unknown field"), "{}", d.message);
    assert!(d.hint.as_ref().unwrap().contains("[theme]"));
}

#[test]
fn the_schema_lists_every_style_and_a_profile_without_the_keys_has_none() {
    let schema = schema(SchemaKind::Profile).to_string();
    for name in puzzle_config::ALERT_STYLES
        .iter()
        .chain(&puzzle_config::CODE_STYLES)
        .chain(&puzzle_config::TABLE_STYLES)
    {
        assert!(schema.contains(&format!("\"{name}\"")), "{name}");
    }
    let dir = workspace("version = \"2\"\n", None);
    let theme = load(dir.path(), &Env::default()).unwrap().targets[0]
        .profile
        .theme
        .clone();
    assert_eq!(theme.alert.style, None);
    assert_eq!(theme.code.style, None);
    assert_eq!(theme.table.style, None);
}

#[test]
fn set_components_edits_in_place() {
    let text = "version = \"2\"\n\n# the design\n[theme]\nid = \"@puzzle/formal\" # keep\n\n[lint]\nenabled = false\n";
    let out = set_components(
        text,
        &ComponentEdit {
            alert: Some("card"),
            code: Some("dark"),
            table: None,
        },
    )
    .unwrap();
    assert!(out.contains("id = \"@puzzle/formal\" # keep"));
    assert!(out.contains("[theme.alert]\nstyle = \"card\""), "{out}");
    assert!(out.contains("[theme.code]\nstyle = \"dark\""), "{out}");
    assert!(!out.contains("[theme.table]"));
    // A second edit changes the key, not the layout.
    let again = set_components(
        &out,
        &ComponentEdit {
            alert: Some("tab"),
            ..ComponentEdit::default()
        },
    )
    .unwrap();
    assert!(again.contains("style = \"tab\"") && !again.contains("\"card\""));
    assert_eq!(
        set_components(text, &ComponentEdit::default()).unwrap(),
        text
    );
    // The result is a valid profile.
    let dir = workspace(&again, None);
    load(dir.path(), &Env::default()).unwrap();
}
