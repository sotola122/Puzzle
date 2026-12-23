//! `schema`, `set_theme` and the `init` file set.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

mod support;

use puzzle_config::{
    Env, SchemaKind, add_target, check_target_name, init_document_files, init_files, load, schema,
    set_theme,
};
use puzzle_diag::codes;
use serde_json::{Value, json};
use support::Workspace;

fn validator(kind: SchemaKind) -> jsonschema::Validator {
    jsonschema::validator_for(&schema(kind)).unwrap()
}

fn toml_json(text: &str) -> Value {
    toml::from_str::<Value>(text).unwrap()
}

// -- schema -----------------------------------------------------------------

const SAMPLE_PROFILE: &str = r##"
version = "2"

[document]
company = "Example Inc."
copyright-year = 2026
logo = "config/assets/logo.svg"
confidential-color = "#c8102e"
stamps = ["Author", "Reviewer"]

[cover]
theme = "mosaic"
ratio = [7, 3]
seed = 4

[theme]
id = "@puzzle/blueprint"
accent = "#2B5797"

[fonts]
body = ["Example Sans"]
dirs = ["config/assets/fonts"]

[toc]
depth = 2

[numbering]
style = "1"

[tables]
break = "keep"
wide-columns = 5

[html]
stylesheets = ["config/extra.css"]

[pdf]
standard = "a-2b"

[dsl.packet]
width = "fixed"

[dsl.packet.font-sizes]
label = 9.5
badge = 8

[format]
list-marker = "*"
patterns = ["a/src/**/*.md"]

[lint]
presets = ["ja-spacing", "ja-technical-writing"]
prh = ["prh.yml"]
dictionary = "dict/system.dic"

[lint.rules]
no-unmatched-pair = true
ja-space-after-question = false
ja-space-between-half-and-full-width = { space = "never" }

[verify]
lint = true

[preview]
port = 9000

[tools]
drawio = ["flatpak", "run", "com.jgraph.drawio.desktop"]
"##;

#[test]
fn the_profile_schema_accepts_a_profile_that_load_accepts() {
    let ws = Workspace::new(&[
        (
            "build-targets.toml",
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n",
        ),
        ("a/src/index.md", "# A\n"),
        ("config/build-profile.toml", SAMPLE_PROFILE),
    ]);
    load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    let validator = validator(SchemaKind::Profile);
    let errors: Vec<String> = validator
        .iter_errors(&toml_json(SAMPLE_PROFILE))
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn the_profile_schema_accepts_the_files_init_and_migrate_write() {
    let validator = validator(SchemaKind::Profile);
    let (_, init_profile) = init_files(None)
        .into_iter()
        .find(|(p, _)| p.ends_with("build-profile.toml"))
        .unwrap();
    assert!(validator.is_valid(&toml_json(&init_profile)));
}

#[test]
fn the_profile_schema_rejects_what_load_rejects() {
    let validator = validator(SchemaKind::Profile);
    let cases: [(&str, Value); 8] = [
        ("unknown key", json!({"version": "2", "mystery": 1})),
        (
            "unknown key in a section",
            json!({"version": "2", "toc": {"deepth": 2}}),
        ),
        ("version missing", json!({"toc": {"depth": 2}})),
        ("version 1", json!({"version": "1"})),
        (
            "depth above 5",
            json!({"version": "2", "toc": {"depth": 6}}),
        ),
        ("port 0", json!({"version": "2", "preview": {"port": 0}})),
        (
            "long-cell below 20",
            json!({"version": "2", "tables": {"long-cell": 10}}),
        ),
        (
            "bad pdf standard",
            json!({"version": "2", "pdf": {"standard": "x"}}),
        ),
    ];
    for (what, instance) in cases {
        assert!(!validator.is_valid(&instance), "{what} was accepted");
    }
    assert!(validator.is_valid(&json!({"version": "2", "pdf": {"standard": ""}})));
    assert!(validator.is_valid(&json!({"version": "2", "numbering": {"style": "1."}})));
    assert!(!validator.is_valid(&json!({"version": "2", "numbering": {"style": "a"}})));
}

#[test]
fn the_targets_schema_matches_the_file_rules() {
    let validator = validator(SchemaKind::Targets);
    let ok = toml_json(
        "[defaults]\nprofile = \"config/x.toml\"\n\n[[targets]]\nid = \"a-1\"\nroot = \"a\"\noutput = \"out/a.pdf\"\nenabled = false\n",
    );
    assert!(validator.is_valid(&ok));
    for bad in [
        json!({}),
        json!({"targets": []}),
        json!({"targets": [{"id": "A", "root": "a"}]}),
        json!({"targets": [{"id": "a"}]}),
        json!({"targets": [{"id": "a", "root": "a", "output": "a.txt"}]}),
        json!({"targets": [{"id": "a", "root": "a", "extra": 1}]}),
    ] {
        assert!(!validator.is_valid(&bad), "{bad} was accepted");
    }
}

// -- set_theme --------------------------------------------------------------

const COMMENTED: &str = "# top comment\nversion = \"2\"\n\n[theme]\n# which theme\nid = \"@puzzle/blueprint\" # trailing\naccent = \"#2B5797\"\n\n[cover]\ntheme   =   \"mosaic\"   # cover\nseed = 3\n";

#[test]
fn set_theme_changes_only_the_value_and_keeps_comments() {
    let out = set_theme(COMMENTED, Some("@local/acme"), None, None).unwrap();
    assert_eq!(
        out,
        COMMENTED.replace(
            "\"@puzzle/blueprint\" # trailing",
            "\"@local/acme\" # trailing"
        )
    );
    let out = set_theme(COMMENTED, None, Some("facet"), None).unwrap();
    assert_eq!(
        out,
        COMMENTED.replace("\"mosaic\"   # cover", "\"facet\"   # cover")
    );
}

#[test]
fn set_theme_sets_both_and_leaves_the_rest_alone() {
    let out = set_theme(COMMENTED, Some("@puzzle/other"), Some("hexagon"), None).unwrap();
    assert!(out.starts_with("# top comment\nversion = \"2\"\n"));
    assert!(out.contains("# which theme\nid = \"@puzzle/other\" # trailing\naccent = \"#2B5797\""));
    assert!(out.contains("theme   =   \"hexagon\"   # cover\nseed = 3\n"));
}

#[test]
fn set_theme_adds_missing_sections_at_the_end() {
    let text = "# profile\nversion = \"2\"\n";
    let out = set_theme(text, Some("@puzzle/blueprint"), Some("mosaic"), None).unwrap();
    assert!(out.starts_with(text));
    let parsed = toml_json(&out);
    assert_eq!(parsed["theme"]["id"], "@puzzle/blueprint");
    assert_eq!(parsed["cover"]["theme"], "mosaic");
}

#[test]
fn set_theme_adds_a_missing_key_to_an_existing_section() {
    let out = set_theme(
        "version = \"2\"\n[cover]\nseed = 1\n",
        None,
        Some("facet"),
        None,
    )
    .unwrap();
    let parsed = toml_json(&out);
    assert_eq!(parsed["cover"]["theme"], "facet");
    assert_eq!(parsed["cover"]["seed"], 1);
}

#[test]
fn set_theme_writes_the_colour_theme_next_to_the_theme_id() {
    let out = set_theme(COMMENTED, None, None, Some("mono")).unwrap();
    let parsed: toml::Table = out.parse().unwrap();
    assert_eq!(parsed["theme"]["colors"].as_str(), Some("mono"));
    assert_eq!(parsed["theme"]["id"].as_str(), Some("@puzzle/blueprint"));
    // The comments stay, and a second call changes the value in place.
    assert!(out.contains("# which theme") && out.contains("# trailing"));
    let again = set_theme(&out, None, None, Some("teal")).unwrap();
    assert_eq!(again, out.replace("\"mono\"", "\"teal\""));
    assert!(set_theme(COMMENTED, None, None, Some("")).is_err());
}

#[test]
fn set_theme_without_arguments_returns_the_text_unchanged() {
    assert_eq!(set_theme(COMMENTED, None, None, None).unwrap(), COMMENTED);
}

#[test]
fn set_theme_result_loads() {
    let ws = Workspace::new(&[
        (
            "build-targets.toml",
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n",
        ),
        ("a/src/index.md", "# A\n"),
        (
            "config/build-profile.toml",
            &set_theme(COMMENTED, Some("@puzzle/blueprint"), Some("facet"), None).unwrap(),
        ),
    ]);
    let workspace = load(ws.path(), &Env::default()).unwrap();
    assert_eq!(
        workspace.targets[0].profile.cover.theme.as_deref(),
        Some("facet")
    );
}

#[test]
fn set_theme_reports_bad_input() {
    let err = set_theme("version = \n", Some("x"), None, None).unwrap_err();
    let d = err.iter().next().unwrap();
    assert_eq!(d.code, codes::E_CONFIG_PARSE);
    assert!(d.span.is_some());
    let err = set_theme("theme = 3\n", Some("x"), None, None).unwrap_err();
    assert_eq!(err.iter().next().unwrap().code, codes::E_CONFIG_SCHEMA);
    let err = set_theme("version = \"2\"\n", Some(""), None, None).unwrap_err();
    assert_eq!(err.iter().next().unwrap().code, codes::E_USAGE);
}

// -- init -------------------------------------------------------------------

fn apply(ws: &Workspace, files: &[(std::path::PathBuf, String)]) {
    for (path, text) in files {
        ws.write(&path.to_string_lossy(), text);
    }
}

fn names(files: &[(std::path::PathBuf, String)]) -> Vec<String> {
    files
        .iter()
        .map(|(p, _)| p.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn init_writes_the_documented_files_and_they_load() {
    let files = init_files(None);
    assert_eq!(
        names(&files),
        [
            "build-targets.toml",
            "config/build-profile.toml",
            "config/assets/logo.svg",
            "docs/src/index.md",
            "docs/assets/resources/drawio/.gitkeep",
            "docs/assets/resources/wavedrom/json/.gitkeep",
            ".gitignore",
        ]
    );
    let ws = Workspace::new(&[]);
    apply(&ws, &files);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    let target = &workspace.targets[0];
    assert_eq!(target.id, "docs");
    assert_eq!(
        workspace.lint.presets,
        [
            puzzle_config::LintPreset::JaSpacing,
            puzzle_config::LintPreset::Links
        ]
    );
    assert_eq!(
        target.profile.document.logo.as_deref(),
        Some("config/assets/logo.svg")
    );
    let logo = files.iter().find(|(p, _)| p.ends_with("logo.svg")).unwrap();
    assert!(logo.1.contains("<svg") && logo.1.contains(">Logo<"));
    let ignore = &files.last().unwrap().1;
    assert!(ignore.lines().any(|l| l == ".puzzle/"));
}

#[test]
fn init_sample_has_front_matter_and_a_title() {
    let files = init_files(None);
    let (_, index) = files.iter().find(|(p, _)| p.ends_with("index.md")).unwrap();
    assert!(index.starts_with("---\ndoc-id: "));
    let front = index.split("---\n").nth(1).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&yaml_free_front(front)).unwrap()).unwrap();
    assert_eq!(parsed["version"], "1.0");
    assert!(index.contains("\n# Docs\n"));
}

/// The scalar keys of a flat front matter, enough to check quoting of `version`.
fn yaml_free_front(front: &str) -> Value {
    let mut map = serde_json::Map::new();
    for line in front
        .lines()
        .filter(|l| !l.starts_with(' ') && l.contains(": "))
    {
        let (k, v) = line.split_once(": ").unwrap();
        map.insert(k.to_owned(), Value::String(v.trim_matches('"').to_owned()));
    }
    Value::Object(map)
}

#[test]
fn init_root_name_names_target_and_directory_and_skips_docs() {
    let files = init_files(Some("spec-a"));
    let all = names(&files);
    assert!(all.contains(&"spec-a/src/index.md".to_owned()));
    assert!(all.contains(&"spec-a/assets/resources/drawio/.gitkeep".to_owned()));
    assert!(all.iter().all(|p| !p.starts_with("docs/")), "{all:?}");
    let ws = Workspace::new(&[]);
    apply(&ws, &files);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(workspace.targets[0].id, "spec-a");
    assert_eq!(workspace.format.patterns, ["spec-a/src/**/*.md"]);
    assert!(ws.read("spec-a/src/index.md").contains("# Spec A"));
}

#[test]
fn adding_a_document_appends_a_three_line_block_and_touches_nothing_else() {
    let existing = "[[targets]]\nid = \"docs\"\nroot = \"docs\"\n";
    let out = add_target(existing, "spec-a").unwrap();
    assert_eq!(
        out,
        format!("{existing}\n[[targets]]\nid = \"spec-a\"\nroot = \"spec-a\"\n")
    );
    // A file without a final newline still gets a clean block.
    let out = add_target("# mine\n[[targets]]\nid = \"docs\"\nroot = \"docs\"", "b").unwrap();
    assert!(out.ends_with("root = \"docs\"\n\n[[targets]]\nid = \"b\"\nroot = \"b\"\n"));
    assert_eq!(toml_json(&out)["targets"].as_array().unwrap().len(), 2);
    let documents = init_document_files("spec-a");
    assert_eq!(names(&documents).len(), 3);
    assert!(names(&documents).iter().all(|p| p.starts_with("spec-a/")));
}

#[test]
fn adding_a_duplicate_id_is_an_init_conflict() {
    let err = add_target("[[targets]]\nid = \"docs\"\nroot = \"x\"\n", "docs").unwrap_err();
    assert_eq!(err.iter().next().unwrap().code, codes::E_INIT_CONFLICT);
}

#[test]
fn target_names_follow_the_id_rule() {
    for ok in ["a", "spec-1", "0"] {
        assert!(check_target_name(ok).is_ok(), "{ok}");
    }
    for bad in ["", "A", "a_b", "a b", "a/b", "é"] {
        let err = check_target_name(bad).unwrap_err();
        assert_eq!(err.iter().next().unwrap().code, codes::E_USAGE, "{bad:?}");
    }
    assert!(add_target("", "Bad").is_err());
}
