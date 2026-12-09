//! `migrate` on fictional version 1 workspaces.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

mod support;

use puzzle_config::{Env, Migration, load, migrate};
use puzzle_diag::{Diagnostics, codes};
use support::{Workspace, at, has_note, paths, written};

const TARGETS: &str = "[[targets]]\nid = \"a\"\nroot = \"a\"\n";
const PROFILE: &str = "config/build-profile.toml";

/// A workspace with one target `a` and the given v1 profile.
fn workspace(profile: &str, extra: &[(&str, &str)]) -> Workspace {
    let ws = Workspace::new(&[
        ("build-targets.toml", TARGETS),
        ("a/src/index.md", "# A\n"),
        (PROFILE, profile),
    ]);
    for (path, text) in extra {
        ws.write(path, text);
    }
    ws
}

fn run(profile: &str, extra: &[(&str, &str)]) -> (Workspace, Migration) {
    let ws = workspace(profile, extra);
    let migration = migrate(ws.path()).unwrap_or_else(|d| panic!("{d:?}"));
    (ws, migration)
}

fn convert(profile: &str) -> (Migration, String) {
    let (_ws, migration) = run(profile, &[]);
    let text = written(&migration, PROFILE).to_owned();
    (migration, text)
}

fn error_codes(result: Result<Migration, Diagnostics>) -> Vec<&'static str> {
    result.unwrap_err().iter().map(|d| d.code).collect()
}

fn s(value: &str) -> toml::Value {
    toml::Value::String(value.to_owned())
}

fn strings(values: &[&str]) -> toml::Value {
    toml::Value::Array(values.iter().map(|v| s(v)).collect())
}

// A profile that writes every v1 key the design lists.
const FULL_TEMPLATE: &str = r##"
version = "1"

[runtime]
defaultRuntime = "podman"
composeCommand = "podman compose"
serviceName = "pdf"
drawioServiceName = "drawio"
watchPort = 8123
workspaceDir = "/workspace"
drawioPath = "/opt/drawio/drawio"

[fonts.body]
families = ["Example Sans", "sans-serif"]
weight = "400"

[fonts.heading]
families = ["Example Sans"]

[fonts.mono]
families = ["Example Mono", "monospace"]

[fonts.watermark]
families = ["Example Sans"]

[render]
mainTitle = "Sample"
mainEntry = "docs/src/index.generated.md"
mainOutput = "dist/sample.pdf"
themes = ["@oldtool/technical-blue", "config/styles/base.css", "config/styles/print.css", "config/extra.css", "@local/acme", "@oldtool/other"]
injectHeader = true
injectToc = true
markdownTocDepth = 4
pdfTocDepth = 3

[render.template]
watermark = false
confidential = true
copyright = false
footerBand = false
pageNumber = false

[template]
watermarkText = "Draft"
companyName = "Example Inc."
copyrightYear = 2026
confidentialText = "Internal"
footerBandLight = "#d4a33a"
footerBandDark = "#7a3b8f"

[tables]
defaultBreakMode = "keep"
splitEnabled = false
splitRowCount = 12
wideColumnThreshold = 5
longCellThreshold = 40
multilineCellThreshold = 2
allowCommentDirectives = false
supportedDirectives = ["compact"]

[format]
enabled = true
prettier = false
listEditing = false
listMarker = "*"
targetPatterns = ["a/src/**/*.md", "extra/**/*.md"]

[format.sectionNumbers]
style = "1."
levels = [2, 3, 4]
enabled = true

[format.headingDecoration]
enabled = true
levels = [2]

[lint]
enabled = false
targetPatterns = ["a/src/**/*.md"]
configFile = "lint.json"
prhFile = "dict/words.yml"

[verify]
lintBeforeBuild = true

[packetDsl]
width = "fixed"
fontFamily = "Example Mono"

[packetDsl.fontSizes]
title = 12
meta = 9
ruler = 7.5
label = 9.5
size = 8
value = 8.5
detailTitle = 9
detailBody = 7
detailStack = 6.5
badge = 6
"##;

const FULL_LINT: &str = r#"{
  "rules": {
    "preset-ja-spacing": {
      "ja-space-between-half-and-full-width": { "space": "never", "lintStyledNode": true },
      "ja-space-after-question": false
    },
    "preset-ja-technical-writing": true,
    "prh": { "rulePaths": ["./dict/terms.yml", "dict/words.yml"] },
    "@textlint-rule/no-unmatched-pair": true,
    "no-todo": true,
    "write-good": { "passive": false }
  },
  "filters": { "comments": true },
  "plugins": ["html"]
}"#;

fn full_v1() -> String {
    FULL_TEMPLATE.to_owned()
}

fn full() -> (Workspace, Migration) {
    run(
        &full_v1(),
        &[
            ("lint.json", FULL_LINT),
            ("config/assets/logo.svg", "<svg/>"),
        ],
    )
}

#[test]
fn runtime_keys_map_or_vanish() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "version"), Some(s("2")));
    assert_eq!(at(out, "preview.port"), Some(toml::Value::Integer(8123)));
    assert_eq!(
        at(out, "tools.drawio"),
        Some(strings(&["/opt/drawio/drawio"]))
    );
    assert!(!out.contains("podman") && !out.contains("workspaceDir"));
}

#[test]
fn fonts_are_noted_and_not_copied() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert!(at(out, "fonts").is_none());
    assert!(has_note(
        &m,
        "fonts.body (Example Sans, sans-serif; weight 400) is not copied"
    ));
    assert!(has_note(&m, "fonts.heading (Example Sans)"));
    assert!(has_note(&m, "fonts.mono (Example Mono, monospace)"));
    assert!(has_note(&m, "fonts.watermark"));
}

#[test]
fn themes_map_to_theme_id_stylesheets_and_notes() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "theme.id"), Some(s("@puzzle/blueprint")));
    assert_eq!(
        at(out, "html.stylesheets"),
        Some(strings(&[
            "config/extra.css",
            "config/themes/acme/theme.css"
        ]))
    );
    assert!(has_note(&m, "HTML output only"));
    assert!(has_note(
        &m,
        "theme other from the version 1 profile was not copied"
    ));
    assert!(has_note(
        &m,
        "the bundled theme technical-blue of a version 1 workspace is now @puzzle/blueprint"
    ));
    for css in ["config/styles/base.css", "config/styles/print.css"] {
        assert!(
            m.notes
                .iter()
                .any(|n| n.starts_with("[W_CONFIG_UNUSED_FILE]") && n.contains(css)),
            "{css}: {:?}",
            m.notes
        );
    }
}

#[test]
fn theme_notes_name_only_the_id() {
    // The scope in front of a version 1 theme id is the predecessor's, and
    // `puzzle migrate` prints notes where logs keep them.
    let scope = "private-corp";
    for theme in ["technical-blue", "other"] {
        let written_profile =
            format!("version = \"1\"\n[render]\nthemes = [\"@{scope}/{theme}\"]\n");
        let (_ws, m) = run(&written_profile, &[]);
        assert!(
            m.notes.iter().all(|note| !note.contains(scope)),
            "{theme}: {:?}",
            m.notes
        );
        assert!(
            !written(&m, PROFILE).contains(scope),
            "{theme}: the written profile names the scope"
        );

        // A failed conversion reports diagnostics instead of notes; they stay
        // clean too. The non-string item is the error, and the scope is in the
        // same array.
        let failing = format!("version = \"1\"\n[render]\nthemes = [\"@{scope}/{theme}\", 1]\n");
        let ws = workspace(&failing, &[]);
        let errors = migrate(ws.path()).unwrap_err();
        assert!(
            errors.iter().any(|d| d.code == codes::E_CONFIG_SCHEMA),
            "{theme}: {errors:?}"
        );
        for diagnostic in &errors {
            assert!(!diagnostic.message.contains(scope), "{theme}: {errors:?}");
            assert!(
                diagnostic
                    .hint
                    .as_deref()
                    .is_none_or(|hint| !hint.contains(scope)),
                "{theme}: {errors:?}"
            );
        }
    }
}

#[test]
fn toc_depth_is_one_less_than_markdown_toc_depth() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "toc.enabled"), Some(toml::Value::Boolean(true)));
    assert_eq!(at(out, "toc.depth"), Some(toml::Value::Integer(3)));
}

#[test]
fn toc_depth_one_disables_the_toc_without_a_depth() {
    let (_, out) = convert("version = \"1\"\n[render]\ninjectToc = true\nmarkdownTocDepth = 1\n");
    assert_eq!(at(&out, "toc.enabled"), Some(toml::Value::Boolean(false)));
    assert_eq!(at(&out, "toc.depth"), None);
}

#[test]
fn missing_markdown_toc_depth_means_depth_one() {
    let (_, out) = convert("version = \"1\"\n[render]\ninjectToc = false\n");
    assert_eq!(at(&out, "toc.enabled"), Some(toml::Value::Boolean(false)));
    assert_eq!(at(&out, "toc.depth"), Some(toml::Value::Integer(1)));
}

#[test]
fn template_flags_and_texts_map_to_document() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    // `render.template.watermark = false` empties the watermark text.
    assert_eq!(at(out, "document.watermark"), Some(s("")));
    assert_eq!(at(out, "document.company"), Some(s("Example Inc.")));
    assert_eq!(
        at(out, "document.copyright-year"),
        Some(toml::Value::Integer(2026))
    );
    assert_eq!(at(out, "document.confidential"), Some(s("Internal")));
    assert_eq!(at(out, "document.logo"), Some(s("config/assets/logo.svg")));
    assert!(has_note(
        &m,
        "render.template.copyright = false is not copied"
    ));
    assert!(has_note(
        &m,
        "render.template.pageNumber = false is not copied"
    ));
    assert!(!out.contains("footerBand") && !out.contains("d4a33a"));
}

#[test]
fn confidential_false_empties_the_confidential_text() {
    let (_, out) = convert(
        "version = \"1\"\n[render.template]\nconfidential = false\n[template]\nconfidentialText = \"Internal\"\n",
    );
    assert_eq!(at(&out, "document.confidential"), Some(s("")));
}

#[test]
fn logo_is_only_written_when_the_file_exists() {
    let (_, out) = convert("version = \"1\"\n");
    assert_eq!(at(&out, "document"), None);
}

#[test]
fn tables_keys_map() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "tables.break"), Some(s("keep")));
    assert_eq!(
        at(out, "tables.directives"),
        Some(toml::Value::Boolean(false))
    );
    assert_eq!(
        at(out, "tables.wide-columns"),
        Some(toml::Value::Integer(5))
    );
    assert_eq!(at(out, "tables.long-cell"), Some(toml::Value::Integer(40)));
    assert_eq!(
        at(out, "tables.multiline-cell"),
        Some(toml::Value::Integer(2))
    );
    assert!(!out.contains("split") && !out.contains("compact"));
}

#[test]
fn format_keys_map() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "format.enabled"), Some(toml::Value::Boolean(true)));
    assert_eq!(at(out, "format.list-marker"), Some(s("*")));
    assert_eq!(
        at(out, "format.patterns"),
        Some(strings(&["a/src/**/*.md", "extra/**/*.md"]))
    );
    assert!(has_note(&m, "format.prettier = false"));
    assert!(has_note(&m, "format.listEditing = false"));
}

#[test]
fn default_target_patterns_are_not_written() {
    let (_, out) = convert(
        "version = \"1\"\n[format]\ntargetPatterns = [\"docs/src/**/*.md\"]\n[lint]\ntargetPatterns = [\"docs/src/**/*.md\"]\n",
    );
    assert_eq!(at(&out, "format.patterns"), None);
    assert_eq!(at(&out, "lint.patterns"), None);
}

#[test]
fn section_numbers_table_form() {
    let (m, out) = convert(
        "version = \"1\"\n[format.sectionNumbers]\nenabled = true\nlevels = [2, 3, 4, 5]\nstyle = \"1.\"\n",
    );
    assert_eq!(
        at(&out, "numbering.enabled"),
        Some(toml::Value::Boolean(true))
    );
    assert_eq!(at(&out, "numbering.depth"), Some(toml::Value::Integer(4)));
    assert_eq!(at(&out, "numbering.style"), Some(s("1.")));
    assert!(!has_note(&m, "levels"));
}

#[test]
fn section_numbers_boolean_form_has_depth_two() {
    let (_, out) = convert("version = \"1\"\n[format]\nsectionNumbers = true\n");
    assert_eq!(
        at(&out, "numbering.enabled"),
        Some(toml::Value::Boolean(true))
    );
    assert_eq!(at(&out, "numbering.depth"), Some(toml::Value::Integer(2)));
}

#[test]
fn section_numbers_without_levels_have_depth_one() {
    let (_, out) = convert("version = \"1\"\n[format.sectionNumbers]\nenabled = true\n");
    assert_eq!(at(&out, "numbering.depth"), Some(toml::Value::Integer(1)));
}

#[test]
fn section_numbers_with_empty_or_h1_only_levels_are_disabled_without_a_depth() {
    for levels in ["[]", "[1]"] {
        let (_, out) = convert(&format!(
            "version = \"1\"\n[format.sectionNumbers]\nenabled = true\nlevels = {levels}\n"
        ));
        assert_eq!(
            at(&out, "numbering.enabled"),
            Some(toml::Value::Boolean(false)),
            "{levels}"
        );
        assert_eq!(at(&out, "numbering.depth"), None, "{levels}");
    }
}

#[test]
fn section_number_levels_that_skip_a_level_are_noted() {
    let (m, out) =
        convert("version = \"1\"\n[format.sectionNumbers]\nenabled = true\nlevels = [2, 4]\n");
    assert_eq!(at(&out, "numbering.depth"), Some(toml::Value::Integer(3)));
    assert!(has_note(&m, "is not a run from 2"));
}

#[test]
fn older_section_number_keys_are_read_like_the_predecessor() {
    let (_, out) = convert(
        "version = \"1\"\n[format]\nsectionNumbers = true\nsectionNumberDepth = 4\nsectionNumbersStyle = \"1\"\n",
    );
    assert_eq!(
        at(&out, "numbering.enabled"),
        Some(toml::Value::Boolean(true))
    );
    assert_eq!(at(&out, "numbering.depth"), Some(toml::Value::Integer(3)));
    assert_eq!(at(&out, "numbering.style"), Some(s("1")));
}

#[test]
fn heading_decoration_is_dropped_silently() {
    let (m, out) =
        convert("version = \"1\"\n[format.headingDecoration]\nenabled = true\nlevels = [2]\n");
    assert!(!out.contains("decoration") && at(&out, "format").is_none());
    assert!(!has_note(&m, "headingDecoration"));
}

#[test]
fn verify_and_packet_keys_map() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "verify.lint"), Some(toml::Value::Boolean(true)));
    assert_eq!(at(out, "dsl.packet.width"), Some(s("fixed")));
    let sizes = at(out, "dsl.packet.font-sizes").unwrap();
    let sizes = sizes.as_table().unwrap();
    let get = |k: &str| {
        sizes[k]
            .as_float()
            .or_else(|| sizes[k].as_integer().map(|i| i as f64))
            .unwrap()
    };
    assert_eq!(get("ruler"), 7.5);
    assert_eq!(get("label"), 9.5);
    assert_eq!(get("size"), 8.0);
    assert_eq!(get("value"), 8.5);
    assert_eq!(get("detail-title"), 9.0);
    assert_eq!(get("detail-body"), 7.0);
    assert_eq!(get("detail-stack"), 6.5);
    assert_eq!(get("badge"), 6.0);
    assert_eq!(sizes.len(), 8, "title and meta are dropped");
    assert!(
        !out.contains("Example Mono"),
        "packetDsl.fontFamily is dropped"
    );
}

#[test]
fn lint_settings_and_textlint_config_convert() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "lint.enabled"), Some(toml::Value::Boolean(false)));
    assert_eq!(at(out, "lint.patterns"), Some(strings(&["a/src/**/*.md"])));
    assert_eq!(
        at(out, "lint.presets"),
        Some(strings(&["ja-spacing", "ja-technical-writing"]))
    );
    // rulePaths first (without `./`), then prhFile, without a duplicate.
    assert_eq!(
        at(out, "lint.prh"),
        Some(strings(&["dict/terms.yml", "dict/words.yml"]))
    );
    let rules = at(out, "lint.rules").unwrap();
    let rules = rules.as_table().unwrap();
    assert_eq!(
        rules["ja-space-after-question"],
        toml::Value::Boolean(false)
    );
    assert_eq!(rules["no-unmatched-pair"], toml::Value::Boolean(true));
    let options = rules["ja-space-between-half-and-full-width"]
        .as_table()
        .unwrap();
    assert_eq!(options["space"], s("never"));
    assert_eq!(options["lintStyledNode"], toml::Value::Boolean(true));
    for rule in AROUND_RULES {
        assert_eq!(rules[rule], toml::Value::Boolean(false), "{rule}");
    }
    assert_eq!(
        rules.len(),
        3 + AROUND_RULES.len(),
        "unknown rules are not copied: {rules:?}"
    );
}

const AROUND_RULES: [&str; 4] = [
    "ja-space-around-code",
    "ja-space-around-link",
    "ja-space-around-emphasis",
    "ja-space-around-strong",
];

fn textlint_only(config: &str) -> Migration {
    run("version = \"1\"\n", &[(".textlintrc.json", config)]).1
}

#[test]
fn ja_spacing_preset_turns_the_rules_the_old_preset_lacks_off() {
    let m = textlint_only("{\"rules\":{\"preset-ja-spacing\":true}}");
    let out = written(&m, PROFILE);
    let rules = at(out, "lint.rules").unwrap();
    let rules = rules.as_table().unwrap();
    assert_eq!(rules.len(), 4);
    for rule in AROUND_RULES {
        assert_eq!(rules[rule], toml::Value::Boolean(false), "{rule}");
    }
    let note = m
        .notes
        .iter()
        .find(|n| n.contains("ja-space-around-code, ja-space-around-link"))
        .expect("a note names the rules");
    assert!(note.contains("set to false") && note.contains("does not run them"));
}

#[test]
fn explicitly_configured_around_rules_are_kept_as_written() {
    let m = textlint_only(
        "{\"rules\":{\"preset-ja-spacing\":{\"ja-space-around-code\":true,\"ja-space-around-strong\":{\"before\":true}}}}",
    );
    let out = written(&m, PROFILE);
    assert_eq!(
        at(out, "lint.rules.ja-space-around-code"),
        Some(toml::Value::Boolean(true))
    );
    assert_eq!(
        at(out, "lint.rules.ja-space-around-strong.before"),
        Some(toml::Value::Boolean(true))
    );
    assert_eq!(
        at(out, "lint.rules.ja-space-around-link"),
        Some(toml::Value::Boolean(false))
    );
    assert_eq!(
        at(out, "lint.rules.ja-space-around-emphasis"),
        Some(toml::Value::Boolean(false))
    );
    let note = m.notes.iter().find(|n| n.contains("set to false")).unwrap();
    assert!(!note.contains("ja-space-around-code") && !note.contains("ja-space-around-strong"));
}

#[test]
fn a_prefixed_explicit_setting_counts_as_configured() {
    let m = textlint_only(
        "{\"rules\":{\"preset-ja-spacing\":{\"ja-spacing/ja-space-around-link\":false}}}",
    );
    let out = written(&m, PROFILE);
    let rules = at(out, "lint.rules").unwrap();
    assert_eq!(rules.as_table().unwrap().len(), 4);
    assert_eq!(
        at(out, "lint.rules.ja-space-around-link"),
        Some(toml::Value::Boolean(false))
    );
}

#[test]
fn nothing_is_added_without_the_ja_spacing_preset() {
    for config in [
        "{\"rules\":{\"preset-ja-technical-writing\":true}}",
        "{\"rules\":{\"preset-ja-spacing\":false}}",
        "{\"rules\":{\"prh\":{\"rulePaths\":[\"prh.yml\"]}}}",
    ] {
        let m = textlint_only(config);
        let out = written(&m, PROFILE);
        assert_eq!(at(out, "lint.rules"), None, "{config}");
        assert!(!has_note(&m, "set to false"), "{config}");
    }
}

#[test]
fn the_around_rules_are_not_added_to_overlays() {
    let (_ws, m) = run(
        "version = \"1\"\n",
        &[
            (
                ".textlintrc.json",
                "{\"rules\":{\"preset-ja-spacing\":true}}",
            ),
            ("config/profiles/a.toml", "[lint]\nenabled = true\n"),
        ],
    );
    assert!(!written(&m, "config/profiles/a.toml").contains("ja-space-around"));
}

#[test]
fn migrated_around_rule_settings_load() {
    let (ws, m) = run(
        "version = \"1\"\n",
        &[(
            ".textlintrc.json",
            "{\"rules\":{\"preset-ja-spacing\":true}}",
        )],
    );
    ws.apply(&m);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(workspace.lint.rules.len(), 4);
}

#[test]
fn unknown_textlint_rules_filters_and_plugins_are_noted() {
    let (_ws, m) = full();
    assert!(has_note(
        &m,
        "the rules no-todo, write-good are not converted"
    ));
    assert!(has_note(&m, "filters (comments) are not converted"));
    assert!(has_note(&m, "plugins (html) are not converted"));
}

#[test]
fn textlintrc_defaults_to_the_dotfile() {
    let (_ws, m) = run(
        "version = \"1\"\n",
        &[(
            ".textlintrc.json",
            "{\"rules\":{\"preset-ja-spacing\":true,\"prh\":{\"rulePaths\":[\"prh.yml\"]}}}",
        )],
    );
    let out = written(&m, PROFILE);
    assert_eq!(at(out, "lint.presets"), Some(strings(&["ja-spacing"])));
    assert_eq!(at(out, "lint.prh"), Some(strings(&["prh.yml"])));
    assert_eq!(at(out, "lint.rules").unwrap().as_table().unwrap().len(), 4);
    assert!(
        m.notes
            .iter()
            .any(|n| n.starts_with("[W_CONFIG_UNUSED_FILE]") && n.contains(".textlintrc.json")),
        "{:?}",
        m.notes
    );
}

#[test]
fn a_missing_textlint_config_writes_nothing() {
    let (_, out) =
        convert("version = \"1\"\n[lint]\nenabled = true\nconfigFile = \"nowhere.json\"\n");
    assert_eq!(at(&out, "lint.presets"), None);
    assert_eq!(at(&out, "lint.rules"), None);
}

#[test]
fn an_invalid_textlint_config_is_a_parse_error_with_a_position() {
    let ws = workspace(
        "version = \"1\"\n",
        &[(".textlintrc.json", "{\n  \"rules\": }\n")],
    );
    let err = migrate(ws.path()).unwrap_err();
    let d = err.iter().next().unwrap();
    assert_eq!(d.code, codes::E_CONFIG_PARSE);
    assert_eq!(d.span.as_ref().map(|s| s.line), Some(2));
}

#[test]
fn prh_file_alone_becomes_the_dictionary_list() {
    let (_, out) = convert("version = \"1\"\n[lint]\nprhFile = \"prh.yml\"\n");
    assert_eq!(at(&out, "lint.prh"), Some(strings(&["prh.yml"])));
}

#[test]
fn dropped_keys_leave_no_trace_in_the_output() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    for gone in [
        "mainTitle",
        "mainEntry",
        "mainOutput",
        "pdfTocDepth",
        "injectHeader",
        "samples",
        "supportedDirectives",
        "splitRowCount",
        "headingDecoration",
    ] {
        assert!(!out.contains(gone), "{gone} leaked into:\n{out}");
    }
}

#[test]
fn unknown_v1_keys_are_noted() {
    let (m, _) = convert("version = \"1\"\nextra = 1\n[tables]\nmystery = true\n");
    assert!(has_note(&m, "unknown key `extra` ignored"));
    assert!(has_note(&m, "unknown key `tables.mystery` ignored"));
}

#[test]
fn a_value_of_the_wrong_type_or_range_is_a_schema_error() {
    for bad in [
        "[runtime]\nwatchPort = 70000\n",
        "[runtime]\nwatchPort = \"8000\"\n",
        "[tables]\nlongCellThreshold = 10\n",
        "[format]\nlistMarker = \"x\"\n",
        "[packetDsl.fontSizes]\nlabel = 0\n",
        "[render]\nmarkdownTocDepth = 9\n",
    ] {
        let ws = workspace(&format!("version = \"1\"\n{bad}"), &[]);
        assert!(
            error_codes(migrate(ws.path())).contains(&codes::E_CONFIG_SCHEMA),
            "{bad}"
        );
    }
}

#[test]
fn output_is_stable_and_follows_the_design_order() {
    let (_ws, m) = full();
    let out = written(&m, PROFILE);
    let headers: Vec<&str> = out.lines().filter(|l| l.starts_with('[')).collect();
    assert_eq!(
        headers,
        [
            "[document]",
            "[theme]",
            "[toc]",
            "[numbering]",
            "[tables]",
            "[html]",
            "[dsl.packet]",
            "[dsl.packet.font-sizes]",
            "[format]",
            "[lint]",
            "[lint.rules]",
            "[verify]",
            "[preview]",
            "[tools]",
        ]
    );
    assert_eq!(
        out.lines().next().unwrap(),
        "# Converted from version 1 by `puzzle migrate`; the original is config/build-profile.v1.toml."
    );
    assert!(out.lines().nth(2).unwrap().starts_with("version = "));
    let document: Vec<&str> = out
        .split("[document]\n")
        .nth(1)
        .unwrap()
        .lines()
        .take_while(|l| !l.is_empty())
        .map(|l| l.split(" = ").next().unwrap())
        .collect();
    assert_eq!(
        document,
        [
            "company",
            "copyright-year",
            "logo",
            "confidential",
            "watermark"
        ]
    );
    let (_ws2, again) = full();
    assert_eq!(again, m, "the same input gives the same output");
}

#[test]
fn migrated_profile_loads_without_errors() {
    let (ws, m) = full();
    ws.apply(&m);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    let target = &workspace.targets[0];
    assert_eq!(target.profile.preview.port, 8123);
    assert_eq!(target.profile.toc.depth, 3);
    assert_eq!(target.profile.numbering.depth, 3);
    assert_eq!(workspace.lint.presets.len(), 2);
    assert!(!workspace.lint.enabled);
}

#[test]
fn writes_keep_the_original_and_add_the_gitignore_line() {
    let (_ws, m) = run(&full_v1(), &[(".gitignore", "dist/\nnode_modules")]);
    assert_eq!(written(&m, "config/build-profile.v1.toml"), full_v1());
    assert_eq!(written(&m, ".gitignore"), "dist/\nnode_modules\n.puzzle/\n");
    assert_eq!(
        paths(&m),
        [
            "config/build-profile.v1.toml",
            "config/build-profile.toml",
            ".gitignore"
        ]
    );
}

#[test]
fn gitignore_is_created_or_left_alone() {
    let (_ws, m) = run("version = \"1\"\n", &[]);
    assert_eq!(written(&m, ".gitignore"), ".puzzle/\n");
    for existing in [".puzzle/\n", "dist/\n/.puzzle\n", ".puzzle"] {
        let (_ws, m) = run("version = \"1\"\n", &[(".gitignore", existing)]);
        assert!(
            !paths(&m).contains(&".gitignore".to_owned()),
            "{existing:?}"
        );
    }
}

#[test]
fn files_that_are_no_longer_read_are_noted() {
    let (_ws, m) = run(
        "version = \"1\"\n",
        &[
            (".prettierrc", "{}"),
            ("package.json", "{}"),
            ("config/styles/base.css", ""),
        ],
    );
    for file in [".prettierrc", "package.json", "config/styles"] {
        assert!(
            m.notes
                .iter()
                .any(|n| n.starts_with("[W_CONFIG_UNUSED_FILE]") && n.contains(file)),
            "{file}: {:?}",
            m.notes
        );
    }
}

#[test]
fn a_version_2_profile_short_circuits() {
    let ws = workspace(
        "version = \"2\"\n[format]\nenabled = true\n",
        &[(".gitignore", "")],
    );
    let m = migrate(ws.path()).unwrap();
    assert_eq!(
        m.writes,
        [] as [(std::path::PathBuf, std::string::String); 0]
    );
    assert!(has_note(&m, "already version 2"));
    // Running the conversion on its own output changes nothing.
    let (ws, first) = full();
    ws.apply(&first);
    let second = migrate(ws.path()).unwrap();
    assert_eq!(
        second.writes,
        [] as [(std::path::PathBuf, std::string::String); 0]
    );
}

#[test]
fn other_versions_are_rejected() {
    for version in ["version = \"3\"\n", "version = 1\n", ""] {
        let ws = workspace(version, &[]);
        assert_eq!(
            error_codes(migrate(ws.path())),
            [codes::E_CONFIG_VERSION],
            "{version:?}"
        );
    }
}

#[test]
fn an_unreadable_profile_is_a_parse_error() {
    let ws = workspace("version = \n", &[]);
    assert_eq!(error_codes(migrate(ws.path())), [codes::E_CONFIG_PARSE]);
}

#[test]
fn without_a_profile_the_error_names_the_profile() {
    let ws = Workspace::new(&[("build-targets.toml", TARGETS)]);
    assert_eq!(error_codes(migrate(ws.path())), [codes::E_CONFIG_NOT_FOUND]);
}

#[test]
fn without_targets_or_legacy_entry_there_is_no_workspace() {
    let ws = Workspace::new(&[(PROFILE, "version = \"1\"\n")]);
    assert_eq!(
        error_codes(migrate(ws.path())),
        [codes::E_WORKSPACE_NOT_FOUND]
    );
}

#[test]
fn legacy_layout_gets_a_targets_file() {
    let ws = Workspace::new(&[
        (PROFILE, "version = \"1\"\n"),
        ("docs/src/index.md", "# Legacy\n"),
    ]);
    let m = migrate(ws.path()).unwrap();
    let targets = written(&m, "build-targets.toml");
    assert_eq!(at(targets, "targets").unwrap().as_array().unwrap().len(), 1);
    let target = &at(targets, "targets").unwrap().as_array().unwrap()[0].clone();
    assert_eq!(target["id"], s("docs"));
    assert_eq!(target["root"], s("docs"));
    assert_eq!(paths(&m)[0], "build-targets.toml");
    ws.apply(&m);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(workspace.targets[0].id, "docs");
    assert!(has_note(&m, "dist/docs/docs.pdf"));
}

#[test]
fn an_existing_targets_file_is_not_touched() {
    let (_ws, m) = run("version = \"1\"\n", &[]);
    assert!(!paths(&m).contains(&"build-targets.toml".to_owned()));
}

#[test]
fn existing_v1_copy_is_a_conflict_and_nothing_is_returned() {
    let ws = workspace(
        "version = \"1\"\n",
        &[("config/build-profile.v1.toml", "old")],
    );
    let err = migrate(ws.path()).unwrap_err();
    assert_eq!(
        err.iter().map(|d| d.code).collect::<Vec<_>>(),
        [codes::E_MIGRATE_CONFLICT]
    );
    assert!(
        err.iter()
            .next()
            .unwrap()
            .message
            .contains("config/build-profile.v1.toml")
    );
}

#[test]
fn conflict_on_an_overlay_copy() {
    let ws = workspace(
        "version = \"1\"\n",
        &[
            (
                "config/profiles/a.toml",
                "[tables]\ndefaultBreakMode = \"keep\"\n",
            ),
            ("config/profiles/a.v1.toml", "old"),
        ],
    );
    let err = migrate(ws.path()).unwrap_err();
    assert!(
        err.iter()
            .next()
            .unwrap()
            .message
            .contains("config/profiles/a.v1.toml")
    );
}

// -- overlays ---------------------------------------------------------------

#[test]
fn overlay_converts_only_the_keys_it_writes() {
    let (ws, m) = run(
        &full_v1(),
        &[(
            "config/profiles/a.toml",
            "[tables]\ndefaultBreakMode = \"keep\"\n[template]\nwatermarkText = \"Review\"\n[render]\ninjectToc = false\n",
        )],
    );
    let overlay = written(&m, "config/profiles/a.toml");
    assert_eq!(at(overlay, "tables.break"), Some(s("keep")));
    assert_eq!(
        at(overlay, "tables.wide-columns"),
        None,
        "no defaults are filled in"
    );
    assert_eq!(at(overlay, "document.watermark"), Some(s("Review")));
    assert_eq!(
        at(overlay, "toc.enabled"),
        Some(toml::Value::Boolean(false))
    );
    assert_eq!(
        at(overlay, "toc.depth"),
        None,
        "no inferred depth in an overlay"
    );
    assert_eq!(at(overlay, "version"), None, "an overlay has no version");
    assert_eq!(
        at(overlay, "document.logo"),
        None,
        "no logo row in an overlay"
    );
    assert_eq!(
        written(&m, "config/profiles/a.v1.toml"),
        "[tables]\ndefaultBreakMode = \"keep\"\n[template]\nwatermarkText = \"Review\"\n[render]\ninjectToc = false\n"
    );
    assert_eq!(
        paths(&m)
            .iter()
            .position(|p| p == "config/profiles/a.v1.toml")
            .unwrap()
            + 1,
        paths(&m)
            .iter()
            .position(|p| p == "config/profiles/a.toml")
            .unwrap()
    );
    let _ = ws;
}

#[test]
fn overlay_sections_that_v2_does_not_allow_are_dropped_with_a_note() {
    let (_ws, m) = run(
        &full_v1(),
        &[(
            "config/profiles/a.toml",
            "[runtime]\nwatchPort = 9000\n[format]\nlistMarker = \"+\"\n[format.sectionNumbers]\nenabled = true\nlevels = [2, 3]\n[verify]\nlintBeforeBuild = false\n[lint]\nenabled = false\n",
        )],
    );
    let overlay = written(&m, "config/profiles/a.toml");
    assert_eq!(
        at(overlay, "numbering.depth"),
        Some(toml::Value::Integer(2))
    );
    assert_eq!(
        at(overlay, "verify.lint"),
        Some(toml::Value::Boolean(false))
    );
    for gone in ["preview", "format", "lint", "port"] {
        assert!(at(overlay, gone).is_none(), "{gone}");
    }
    for section in ["preview", "format", "lint"] {
        assert!(
            has_note(
                &m,
                &format!("config/profiles/a.toml: [{section}] is not allowed in an overlay")
            ),
            "{section}: {:?}",
            m.notes
        );
    }
}

#[test]
fn overlays_from_targets_defaults_and_directory_are_each_converted_once() {
    let targets = "[defaults]\nprofile = \"config/shared-overlay.toml\"\n\n[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/profiles/a.toml\"\n\n[[targets]]\nid = \"b\"\nroot = \"b\"\nprofile = \"config/shared-overlay.toml\"\n";
    let ws = Workspace::new(&[
        ("build-targets.toml", targets),
        (PROFILE, "version = \"1\"\n"),
        ("config/shared-overlay.toml", "[pdf]\n"),
        (
            "config/profiles/a.toml",
            "[tables]\ndefaultBreakMode = \"keep\"\n",
        ),
        (
            "config/profiles/c.toml",
            "[tables]\ndefaultBreakMode = \"auto\"\n",
        ),
        ("config/profiles/c.v1.toml", ""),
    ]);
    // The pre-existing copy of c is a conflict, so drop it and look at the rest.
    std::fs::remove_file(ws.path().join("config/profiles/c.v1.toml")).unwrap();
    let m = migrate(ws.path()).unwrap();
    let converted: Vec<String> = paths(&m)
        .into_iter()
        .filter(|p| p.starts_with("config/"))
        .collect();
    assert_eq!(
        converted,
        [
            "config/build-profile.v1.toml",
            "config/build-profile.toml",
            "config/profiles/a.v1.toml",
            "config/profiles/a.toml",
            "config/profiles/c.v1.toml",
            "config/profiles/c.toml",
            "config/shared-overlay.v1.toml",
            "config/shared-overlay.toml",
        ]
    );
}

#[test]
fn overlay_outside_config_or_missing_is_noted_and_skipped() {
    let ws = Workspace::new(&[
        (
            "build-targets.toml",
            "[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"elsewhere.toml\"\n\n[[targets]]\nid = \"b\"\nroot = \"b\"\nprofile = \"config/missing.toml\"\n",
        ),
        (PROFILE, "version = \"1\"\n"),
        ("elsewhere.toml", ""),
    ]);
    let m = migrate(ws.path()).unwrap();
    assert!(has_note(&m, "`elsewhere.toml` is outside config/"));
    assert!(has_note(&m, "`config/missing.toml` was not found"));
    assert_eq!(
        paths(&m),
        [
            "config/build-profile.v1.toml",
            "config/build-profile.toml",
            ".gitignore"
        ]
    );
}

#[test]
fn migrated_overlay_loads_and_applies_over_the_new_profile() {
    let (ws, m) = run(
        "version = \"1\"\n[tables]\nwideColumnThreshold = 6\n",
        &[(
            "config/profiles/a.toml",
            "[tables]\ndefaultBreakMode = \"keep\"\n",
        )],
    );
    ws.apply(&m);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    let tables = workspace.targets[0].profile.tables;
    assert_eq!(tables.break_mode, puzzle_config::BreakMode::Keep);
    assert_eq!(tables.wide_columns, 6);
}

#[test]
fn migrated_workspace_is_idempotent_after_applying() {
    let (ws, m) = full();
    ws.apply(&m);
    let second = migrate(ws.path()).unwrap();
    assert_eq!(
        second.writes,
        [] as [(std::path::PathBuf, std::string::String); 0]
    );
}

#[test]
fn a_workspace_with_crlf_line_breaks_migrates_and_loads() {
    let crlf = |text: &str| text.replace('\n', "\r\n");
    let ws = Workspace::new(&[
        (
            "build-targets.toml",
            &crlf("[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/profiles/a.toml\"\n"),
        ),
        ("a/src/index.md", "# A\r\n"),
        (
            PROFILE,
            &crlf("version = \"1\"\n[tables]\nwideColumnThreshold = 6\n"),
        ),
        (
            "config/profiles/a.toml",
            &crlf("[tables]\ndefaultBreakMode = \"keep\"\n"),
        ),
        (".gitignore", "target/\r\n"),
    ]);
    let m = migrate(ws.path()).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(
        paths(&m),
        [
            "config/build-profile.v1.toml",
            "config/build-profile.toml",
            "config/profiles/a.v1.toml",
            "config/profiles/a.toml",
            ".gitignore"
        ]
    );
    assert_eq!(written(&m, ".gitignore"), "target/\r\n.puzzle/\r\n");
    ws.apply(&m);
    let workspace = load(ws.path(), &Env::default()).unwrap_or_else(|d| panic!("{d:?}"));
    let tables = workspace.targets[0].profile.tables;
    assert_eq!(tables.break_mode, puzzle_config::BreakMode::Keep);
    assert_eq!(tables.wide_columns, 6);
}
