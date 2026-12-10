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
fn an_overlay_changes_the_headings_captions_quotes_and_lists_key_by_key() {
    let dir = workspace(
        "version = \"2\"\n[theme.heading]\nstyle = \"rule\"\nchapter-break = false\n[theme.caption]\nstyle = \"strip\"\nposition = \"above\"\n[theme.quote]\nstyle = \"bar\"\n",
        Some(
            "[theme.heading]\nstyle = \"side\"\n[theme.caption]\nposition = \"below\"\n[theme.list]\nstyle = \"dash\"\n",
        ),
    );
    let theme = load(dir.path(), &Env::default()).unwrap().targets[0]
        .profile
        .theme
        .clone();
    assert_eq!(theme.heading.style.as_deref(), Some("side"));
    // Written in the profile only: kept.
    assert_eq!(theme.heading.chapter_break, Some(false));
    assert_eq!(theme.caption.style.as_deref(), Some("strip"));
    assert_eq!(theme.caption.position.as_deref(), Some("below"));
    assert_eq!(theme.quote.style.as_deref(), Some("bar"));
    assert_eq!(theme.list.style.as_deref(), Some("dash"));
}

#[test]
fn an_unknown_key_in_a_new_component_table_is_refused() {
    let dir = workspace("version = \"2\"\n[theme.list]\nmarker = \"x\"\n", None);
    assert!(load(dir.path(), &Env::default()).is_err());
    let dir = workspace(
        "version = \"2\"\n",
        Some("[theme.heading]\nchapter_break = true\n"),
    );
    assert!(load(dir.path(), &Env::default()).is_err());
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
        .chain(&puzzle_config::HEADING_STYLES)
        .chain(&puzzle_config::CAPTION_STYLES)
        .chain(&puzzle_config::CAPTION_POSITIONS)
        .chain(&puzzle_config::QUOTE_STYLES)
        .chain(&puzzle_config::LIST_STYLES)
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
    assert_eq!(theme.heading.style, None);
    assert_eq!(theme.heading.chapter_break, None);
    assert_eq!(theme.caption.style, None);
    assert_eq!(theme.caption.position, None);
    assert_eq!(theme.quote.style, None);
    assert_eq!(theme.list.style, None);
}

#[test]
fn set_components_edits_in_place() {
    let text = "version = \"2\"\n\n# the design\n[theme]\nid = \"@puzzle/formal\" # keep\n\n[lint]\nenabled = false\n";
    let out = set_components(
        text,
        &ComponentEdit {
            alert: Some("card"),
            code: Some("dark"),
            heading: Some("block"),
            list: Some("dot"),
            ..ComponentEdit::default()
        },
    )
    .unwrap();
    assert!(out.contains("[theme.heading]\nstyle = \"block\""), "{out}");
    assert!(out.contains("[theme.list]\nstyle = \"dot\""), "{out}");
    assert!(!out.contains("[theme.quote]") && !out.contains("[theme.caption]"));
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
