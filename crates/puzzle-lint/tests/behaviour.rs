//! Behaviour that is Puzzle's own: configuration, diagnostics, fixing,
//! reporting, and dictionary features the upstream suites do not cover.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::needless_pass_by_value,
    reason = "integration tests fail by panicking and pass fixtures by value"
)]

use std::path::{Path, PathBuf};

use puzzle_diag::{Severity, codes};
use puzzle_lint::{
    BrokenHeading, DeadUrl, Forbid, LintConfig, Linter, Preset, RuleSetting, lint, lint_text,
    stylish,
};
use serde_json::{Value, json};

fn spacing() -> LintConfig {
    LintConfig {
        presets: vec![Preset::JaSpacing],
        ..LintConfig::default()
    }
}

fn rule_config(rule: &str, setting: RuleSetting) -> LintConfig {
    LintConfig {
        rules: [(rule.to_string(), setting)].into(),
        ..LintConfig::default()
    }
}

fn options(value: Value) -> RuleSetting {
    RuleSetting::Options(value.as_object().unwrap().clone())
}

fn rules_of(text: &str, config: &LintConfig) -> Vec<String> {
    lint_text(text, config, false)
        .unwrap()
        .messages
        .into_iter()
        .map(|m| m.rule)
        .collect()
}

fn prh_config(yaml: &str) -> (tempfile::TempDir, LintConfig) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prh.yml");
    std::fs::write(&path, yaml).unwrap();
    let config = LintConfig {
        prh: vec![path],
        ..LintConfig::default()
    };
    (dir, config)
}

fn prh_messages(yaml: &str, text: &str) -> Vec<String> {
    let (_dir, config) = prh_config(yaml);
    lint_text(text, &config, false)
        .unwrap()
        .messages
        .into_iter()
        .map(|m| m.message)
        .collect()
}

// --- which rules run ---------------------------------------------------

#[test]
fn nothing_but_section_refs_runs_without_a_preset() {
    let report = lint_text("これは test です。§1 を参照", &LintConfig::default(), false).unwrap();
    assert_eq!(
        report
            .messages
            .iter()
            .map(|m| m.rule.as_str())
            .collect::<Vec<_>>(),
        ["validate-section-refs"]
    );
}

#[test]
fn a_preset_switches_its_rules_on_and_false_switches_one_off() {
    let text = "「かぎ」 の後。カタカナ　カタカナ";
    assert_eq!(
        rules_of(text, &spacing()),
        [
            "ja-spacing/ja-no-space-around-parentheses",
            "ja-spacing/ja-nakaguro-or-halfwidth-space-between-katakana"
        ]
    );
    let mut config = spacing();
    config.rules.insert(
        "ja-no-space-around-parentheses".into(),
        RuleSetting::Enabled(false),
    );
    assert_eq!(
        rules_of(text, &config),
        ["ja-spacing/ja-nakaguro-or-halfwidth-space-between-katakana"]
    );
}

#[test]
fn a_rule_can_be_switched_on_without_its_preset() {
    let config = rule_config("ja-space-after-question", RuleSetting::Enabled(true));
    assert_eq!(
        rules_of("本当？ 次の文", &config),
        ["ja-spacing/ja-space-after-question"]
    );
}

#[test]
fn rule_keys_accept_textlints_group_prefix() {
    let config = rule_config(
        "ja-spacing/ja-space-after-question",
        RuleSetting::Enabled(true),
    );
    assert_eq!(
        rules_of("本当？ 次の文", &config),
        ["ja-spacing/ja-space-after-question"]
    );
}

#[test]
fn rules_that_read_morphemes_need_the_dictionary() {
    let config = LintConfig {
        presets: vec![Preset::JaTechnicalWriting],
        ..LintConfig::default()
    };
    let errors = Linter::new(&config).err().unwrap();
    let error = errors.iter().next().unwrap();
    assert_eq!(error.code, codes::E_LINT_DICTIONARY);
    for name in [
        "max-ten",
        "no-doubled-joshi",
        "no-mix-dearu-desumasu",
        "ja-no-abusage",
    ] {
        assert!(
            error.message.contains(name),
            "{name} missing in {}",
            error.message
        );
    }
    // The rules that need no dictionary are not named.
    assert!(!error.message.contains("sentence-length"));
}

#[test]
fn the_preset_without_those_rules_needs_no_dictionary() {
    let off = [
        "max-ten",
        "no-mix-dearu-desumasu",
        "no-double-negative-ja",
        "no-dropping-the-ra",
        "no-doubled-conjunctive-particle-ga",
        "no-doubled-conjunction",
        "no-doubled-joshi",
        "ja-no-weak-phrase",
        "ja-no-successive-word",
        "ja-no-abusage",
        "ja-no-redundant-expression",
    ];
    let config = LintConfig {
        presets: vec![Preset::JaTechnicalWriting],
        rules: off
            .iter()
            .map(|r| (r.to_string(), RuleSetting::Enabled(false)))
            .collect(),
        ..LintConfig::default()
    };
    let linter = Linter::new(&config).unwrap();
    assert!(linter.warnings.is_empty());
    let report = lint_text("これは文です！", &config, false).unwrap();
    assert_eq!(report.messages.len(), 1);
    assert_eq!(
        report.messages[0].rule,
        "ja-technical-writing/no-exclamation-question-mark"
    );
}

#[test]
fn a_missing_or_foreign_dictionary_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let foreign = dir.path().join("not-a-dictionary.dic");
    std::fs::write(&foreign, b"this is not a dictionary").unwrap();
    for path in [dir.path().join("missing.dic"), foreign] {
        let config = LintConfig {
            rules: [("max-ten".to_string(), RuleSetting::Enabled(true))].into(),
            dictionary: Some(path.clone()),
            ..LintConfig::default()
        };
        let errors = Linter::new(&config).err().unwrap();
        let error = errors.iter().next().unwrap();
        assert_eq!(error.code, codes::E_LINT_DICTIONARY, "{}", path.display());
        assert!(
            error.message.contains(path.to_str().unwrap()),
            "{}",
            error.message
        );
    }
}

#[test]
fn technical_writing_preset_options_are_the_presets() {
    // `max-comma` is 3 in the preset and 4 for a rule turned on alone.
    let text = "a, b, c, d, e";
    let preset = LintConfig {
        presets: vec![Preset::JaTechnicalWriting],
        rules: [("max-ten".to_string(), RuleSetting::Enabled(false))]
            .into_iter()
            .chain(
                [
                    "no-mix-dearu-desumasu",
                    "no-double-negative-ja",
                    "no-dropping-the-ra",
                    "no-doubled-conjunctive-particle-ga",
                    "no-doubled-conjunction",
                    "no-doubled-joshi",
                    "ja-no-weak-phrase",
                    "ja-no-successive-word",
                    "ja-no-abusage",
                    "ja-no-redundant-expression",
                ]
                .map(|r| (r.to_string(), RuleSetting::Enabled(false))),
            )
            .collect(),
        ..LintConfig::default()
    };
    assert!(rules_of(text, &preset).contains(&"ja-technical-writing/max-comma".to_string()));
    let alone = rule_config("max-comma", RuleSetting::Enabled(true));
    assert!(
        rules_of(text, &alone)
            .iter()
            .all(|r| r != "ja-technical-writing/max-comma")
    );
    assert!(
        rules_of("a, b, c, d, e, f", &alone)
            .contains(&"ja-technical-writing/max-comma".to_string())
    );
}

#[test]
fn unknown_rule_ids_are_warned_about() {
    let config = rule_config("no-such-rule", RuleSetting::Enabled(true));
    let linter = Linter::new(&config).unwrap();
    let warning = linter.warnings.iter().next().unwrap();
    assert_eq!(warning.code, codes::W_LINT_RULE_UNAVAILABLE);
    assert!(warning.message.contains("no-such-rule"));
}

#[test]
fn bad_rule_options_are_a_config_error() {
    let config = rule_config(
        "ja-space-between-half-and-full-width",
        options(json!({"space": "sometimes"})),
    );
    let errors = Linter::new(&config).err().unwrap();
    assert_eq!(errors.iter().next().unwrap().code, codes::E_CONFIG_SCHEMA);
}

// --- fixing -------------------------------------------------------------

#[test]
fn fix_repairs_and_reports_what_is_left() {
    // The katakana rule has no fix, so its finding stays.
    let text = "（ 括弧）です。カタカナ　カタカナ！ 次";
    let report = lint_text(text, &spacing(), true).unwrap();
    assert_eq!(
        report.fixed.as_deref(),
        Some("（括弧）です。カタカナ　カタカナ！　次")
    );
    assert_eq!(report.applied.len(), 2);
    assert_eq!(
        report
            .messages
            .iter()
            .map(|m| m.rule.as_str())
            .collect::<Vec<_>>(),
        ["ja-spacing/ja-nakaguro-or-halfwidth-space-between-katakana"]
    );
}

#[test]
fn fix_without_a_change_returns_no_text() {
    let report = lint_text("問題のない文です。", &spacing(), true).unwrap();
    assert_eq!(report.fixed, None);
    assert_eq!(report.messages, [] as [puzzle_lint::Message; 0]);
}

#[test]
fn lint_without_fix_changes_nothing() {
    let report = lint_text("（ 括弧）", &spacing(), false).unwrap();
    assert_eq!(report.fixed, None);
    assert_eq!(report.applied, [] as [puzzle_lint::Message; 0]);
    assert_eq!(report.messages.len(), 1);
    assert!(report.messages[0].fixable);
}

#[test]
fn two_findings_on_one_space_are_fixed_once() {
    // `（ ）` is reported once from each bracket, for the same space.
    let report = lint_text("（ ）", &spacing(), true).unwrap();
    assert_eq!(report.fixed.as_deref(), Some("（）"));
}

#[test]
fn fixes_run_rule_after_rule_on_the_text_the_last_one_left() {
    // The dictionary runs first and makes `ウェブ`; the full-width rule then
    // leaves the katakana pair alone, while it would remove the space in
    // `Web サーバ` if the half/full rule had run first and `Web` stayed.
    let (_dir, mut config) =
        prh_config("version: 1\nrules:\n  - expected: ウェブ\n    pattern: Web\n");
    config.presets = vec![Preset::JaSpacing];
    let report = lint_text("Web サーバ", &config, true).unwrap();
    assert_eq!(report.fixed.as_deref(), Some("ウェブ サーバ"));
}

// --- positions ----------------------------------------------------------

#[test]
fn columns_count_utf16_units() {
    // The emoji is two units, so the space after `abc` is at column 6.
    let config = rule_config(
        "ja-space-between-half-and-full-width",
        options(json!({"space": "never"})),
    );
    let report = lint_text("😀abc あ", &config, false).unwrap();
    assert_eq!((report.messages[0].line, report.messages[0].column), (1, 6));
}

#[test]
fn a_space_after_a_supplementary_kanji_is_found_and_fixed_whole() {
    let config = rule_config("ja-no-space-between-full-width", RuleSetting::Enabled(true));
    let report = lint_text("𠮷 野家", &config, true).unwrap();
    assert_eq!(report.fixed.as_deref(), Some("𠮷野家"));
}

#[test]
fn front_matter_is_not_text() {
    let report = lint_text(
        "---\ntitle: 日本語 と English\n---\n\n本文です。\n",
        &spacing(),
        false,
    )
    .unwrap();
    assert_eq!(report.messages, [] as [puzzle_lint::Message; 0]);
}

#[test]
fn code_blocks_comments_and_html_are_not_text() {
    let text =
        "```\n日本語 と English\n```\n\n<!-- 日本語 と English -->\n\n    日本語 と English\n";
    assert_eq!(
        lint_text(text, &spacing(), false).unwrap().messages,
        [] as [puzzle_lint::Message; 0]
    );
}

#[test]
fn block_quotes_headings_and_cells_are_styled_text() {
    // Plain rules skip them; `lintStyledNode` brings them in.
    let text = "> 引用 と text\n\n# 見出し text\n\n| 列 text |\n| --- |\n| 値 |\n";
    let plain = rule_config(
        "ja-space-between-half-and-full-width",
        options(json!({"space": "never"})),
    );
    assert_eq!(
        lint_text(text, &plain, false).unwrap().messages,
        [] as [puzzle_lint::Message; 0]
    );
    let styled = rule_config(
        "ja-space-between-half-and-full-width",
        options(json!({"space": "never", "lintStyledNode": true})),
    );
    let lines: Vec<u32> = lint_text(text, &styled, false)
        .unwrap()
        .messages
        .iter()
        .map(|m| m.line)
        .collect();
    assert_eq!(lines, [1, 3, 5]);
}

// --- prh -----------------------------------------------------------------

#[test]
fn prh_reports_the_actual_and_expected_text_and_the_prh_note() {
    let yaml = "rules:\n  - expected: ウェブ\n    pattern: Web\n    prh: 表記を統一する\n";
    assert_eq!(
        prh_messages(yaml, "Web を使う"),
        ["Web => ウェブ\n表記を統一する"]
    );
}

#[test]
fn prh_without_a_pattern_matches_full_width_and_other_case() {
    let yaml = "rules:\n  - expected: JavaScript\n";
    assert_eq!(
        prh_messages(yaml, "ＪａｖａＳｃｒｉｐｔ と javascript と JavaScript"),
        [
            "ＪａｖａＳｃｒｉｐｔ => JavaScript",
            "javascript => JavaScript"
        ]
    );
}

#[test]
fn prh_expected_can_use_capture_groups() {
    let yaml = "rules:\n  - expected: $1ソフトウェア\n    pattern: /(広義の)?ソフトウエア/\n";
    assert_eq!(
        prh_messages(yaml, "広義のソフトウエアとソフトウエア"),
        [
            "広義のソフトウエア => 広義のソフトウェア",
            "ソフトウエア => ソフトウェア"
        ]
    );
}

#[test]
fn prh_word_boundary_is_ascii() {
    let yaml =
        "rules:\n  - expected: JS\n    pattern: js\n    options:\n      wordBoundary: true\n";
    assert_eq!(prh_messages(yaml, "jsの話。ajs と json"), ["js => JS"]);
}

#[test]
fn prh_regexp_must_empty_stands_in_for_lookbehind() {
    let yaml = "rules:\n  - expected: 事\n    pattern: /(記|大)?事/\n    regexpMustEmpty: $1\n";
    assert_eq!(prh_messages(yaml, "記事と大事と物事"), ["事 => 事"; 0]);
}

#[test]
fn prh_pattern_lists_and_flags() {
    let yaml =
        "rules:\n  - expected: Jquery\n    patterns:\n      - /jquery/i\n      - /ジェイクエリ/i\n";
    assert_eq!(
        prh_messages(yaml, "JQUERY と jquery と Jquery"),
        ["JQUERY => Jquery", "jquery => Jquery"]
    );
}

#[test]
fn prh_flag_mismatch_in_a_pattern_list_is_an_error() {
    let (_dir, config) =
        prh_config("rules:\n  - expected: x\n    patterns:\n      - /a/i\n      - /b/\n");
    let errors = Linter::new(&config).err().unwrap();
    assert_eq!(errors.iter().next().unwrap().code, codes::E_LINT_DICTIONARY);
}

#[test]
fn prh_specs_are_checked_on_load() {
    let (_dir, config) = prh_config(
        "rules:\n  - expected: 作成\n    pattern: 作製\n    specs:\n      - from: 作製する\n        to: 作る\n",
    );
    let errors = Linter::new(&config).err().unwrap();
    let error = errors.iter().next().unwrap();
    assert_eq!(error.code, codes::E_LINT_DICTIONARY);
    assert!(error.message.contains("spec failed"), "{}", error.message);
}

#[test]
fn prh_disable_comments_switch_rules_off() {
    let yaml = "rules:\n  - expected: ウェブ\n    pattern: Web\n  - expected: サーバー\n    pattern: /サーバ(?!ー)/\n";
    // Paragraphs are separated by blank lines. In the first, `prh:disable:Web`
    // skips every `Web` match. The second has a bare `prh:disable`, which
    // skips the whole paragraph. In the third the pragma shares its line with
    // the other matches, so they overlap it and are dropped as well. The
    // fourth is checked normally.
    let text = "Web サーバ\nprh:disable:Web\nサーバ Web\n\nprh:disable の Web サーバ\n\nWeb とサーバ prh:disable:Web\n\nWeb サーバ\n";
    assert_eq!(
        prh_messages(yaml, text),
        [
            "サーバ => サーバー",
            "サーバ => サーバー",
            "Web => ウェブ",
            "サーバ => サーバー"
        ]
    );
}

#[test]
fn prh_files_merge_and_imports_are_followed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.yml"),
        "version: 1\nrules:\n  - expected: 甲\n    pattern: こう\nimports:\n  - path: more.yml\n    ignoreRules:\n      - expected: 丙\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("more.yml"),
        "version: 1\nrules:\n  - expected: 乙\n    pattern: おつ\n  - expected: 丙\n    pattern: へい\n  - expected: 甲\n    pattern: かぶり\n",
    )
    .unwrap();
    let config = LintConfig {
        prh: vec![dir.path().join("main.yml")],
        ..LintConfig::default()
    };
    // `丙` is ignored on import; the second `甲` loses to the first.
    let report = lint_text("こうと、おつと、へいと、かぶり", &config, false).unwrap();
    assert_eq!(
        report
            .messages
            .iter()
            .map(|m| m.message.as_str())
            .collect::<Vec<_>>(),
        ["こう => 甲", "おつ => 乙"]
    );
}

#[test]
fn prh_fixture_dictionaries_with_imports_load() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/prh");
    let config = LintConfig {
        prh: vec![dir.join("imports.yml")],
        ..LintConfig::default()
    };
    // The imported rules `a` and `b` have no pattern: they match the letter
    // itself in any case and in full width.
    let report = lint_text("Ａ と B と a", &config, false).unwrap();
    assert_eq!(
        report
            .messages
            .iter()
            .map(|m| m.message.as_str())
            .collect::<Vec<_>>(),
        ["Ａ => a", "B => b"]
    );
}

#[test]
fn prh_on_without_a_dictionary_is_an_error() {
    let config = rule_config("prh", RuleSetting::Enabled(true));
    let errors = Linter::new(&config).err().unwrap();
    assert_eq!(errors.iter().next().unwrap().code, codes::E_LINT_DICTIONARY);
}

#[test]
fn a_missing_dictionary_file_is_an_error() {
    let config = LintConfig {
        prh: vec![PathBuf::from("/no/such/prh.yml")],
        ..LintConfig::default()
    };
    let report = lint(&[], &config, false);
    assert!(report.diagnostics.has_errors());
    assert_eq!(
        report.diagnostics.iter().next().unwrap().code,
        codes::E_LINT_DICTIONARY
    );
}

#[test]
fn prh_rule_options_pick_the_nodes_to_check() {
    let yaml = "rules:\n  - expected: ウェブ\n    pattern: Web\n";
    let (_dir, mut config) = prh_config(yaml);
    let text = "*Web* と [Web](https://example.com) と `Web` と\n\n> Web\n\n# Web\n";
    let all = lint_text(text, &config, false).unwrap();
    assert_eq!(
        all.messages.len(),
        1,
        "only the heading by default: {all:?}"
    );
    assert_eq!(all.messages[0].line, 5);
    config.rules.insert(
        "prh".into(),
        options(json!({
            "checkLink": true, "checkBlockQuote": true, "checkEmphasis": true, "checkHeader": false
        })),
    );
    let lines: Vec<u32> = lint_text(text, &config, false)
        .unwrap()
        .messages
        .iter()
        .map(|m| m.line)
        .collect();
    assert_eq!(lines, [1, 1, 3]);
}

// --- files and output ----------------------------------------------------

#[test]
fn lint_reads_files_and_reports_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.md");
    let bad = dir.path().join("bad.md");
    std::fs::write(&good, "問題のない文です。\n").unwrap();
    std::fs::write(&bad, "（ 括弧）と§2を見よ\n").unwrap();
    let report = lint(&[good, bad.clone()], &spacing(), false);
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.violation_count(), 2);
    let failure = report.failure().unwrap();
    assert_eq!(failure.code, codes::E_LINT_FAILURE);
    assert_eq!(failure.message, "2 lint problems in 1 file");
    assert_eq!(report.files[1].path, bad);
    // Nothing is written by the library.
    assert_eq!(
        std::fs::read_to_string(&report.files[1].path).unwrap(),
        "（ 括弧）と§2を見よ\n"
    );
}

#[test]
fn an_unreadable_file_is_reported() {
    let report = lint(&[PathBuf::from("/no/such/file.md")], &spacing(), false);
    assert!(report.diagnostics.has_errors());
    assert_eq!(report.files, [] as [puzzle_lint::FileReport; 0]);
}

#[test]
fn stylish_output_has_textlints_layout() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.md");
    std::fs::write(&path, "「か」 の。\nカタカナ　カタカナ\n").unwrap();
    let report = lint(std::slice::from_ref(&path), &spacing(), false);
    let out = stylish(&report, false);
    // Laid out as textlint's formatter prints the same findings.
    let expected = format!(
        "\n{}\n  1:4  ✓ error  かっこの外側、内側ともにスペースを入れません。                            ja-spacing/ja-no-space-around-parentheses\n  2:5  error    カタカナ語間は中黒（・）または半角スペースを用いてカタカナ語を区切ります  ja-spacing/ja-nakaguro-or-halfwidth-space-between-katakana\n\n✖ 2 problems (2 errors, 0 warnings, 0 infos)\n✓ 1 fixable problem.\nTry to run: $ puzzle lint --fix\n",
        puzzle_diag::slash_path(&path)
    );
    assert_eq!(out, expected);
    assert_eq!(stylish(&lint(&[], &spacing(), false), false), "");
}

fn forbid(pattern: &str, severity: Severity) -> LintConfig {
    LintConfig {
        forbid: vec![Forbid {
            pattern: pattern.into(),
            message: "書き直す".into(),
            severity,
        }],
        ..LintConfig::default()
    }
}

/// `line:column rule` of each finding.
fn places(text: &str, config: &LintConfig) -> Vec<String> {
    lint_text(text, config, false)
        .unwrap()
        .messages
        .into_iter()
        .map(|m| format!("{}:{} {}", m.line, m.column, m.rule))
        .collect()
}

#[test]
fn forbid_finds_words_in_all_text_and_not_in_code() {
    let text = "# 適宜\n\n[適宜](a.md) `適宜`\n\n| 適宜 |\n| --- |\n| x |\n\n```\n適宜\n```\n";
    assert_eq!(
        places(text, &forbid("適宜", Severity::Error)),
        ["1:3 forbid", "3:2 forbid", "5:3 forbid"]
    );
    let report = lint_text(
        "a\n/ \nb\n",
        &forbid("/^\\/\\s*$/m", Severity::Error),
        false,
    )
    .unwrap();
    assert_eq!(report.messages.len(), 1);
    assert_eq!(report.messages[0].message, "/ : 書き直す");
    // A pattern that can match nothing does not report nothing.
    assert!(places("abc", &forbid("/x*/", Severity::Error)).is_empty());
}

#[test]
fn a_bad_pattern_names_its_key() {
    let bad = lint_text("a", &forbid("/(/", Severity::Error), false).unwrap_err();
    let bad = bad.iter().next().unwrap();
    assert_eq!(bad.code, codes::E_CONFIG_SCHEMA);
    assert!(bad.message.contains("forbid[0].pattern"), "{}", bad.message);
    let config = LintConfig {
        allow: vec!["ok".into(), "/[/".into()],
        ..LintConfig::default()
    };
    let bad = lint_text("a", &config, false).unwrap_err();
    assert!(bad.iter().next().unwrap().message.contains("allow[1]"));
}

#[test]
fn allow_silences_the_findings_inside_its_match() {
    let mut config = forbid("等", Severity::Error);
    config.allow = vec!["同等".into(), "/（ 例\\d）/".into()];
    assert_eq!(places("同等で、等しい。", &config), ["1:5 forbid"]);
    // A fix that touches an allowed range is not applied.
    config.presets = vec![Preset::JaSpacing];
    let report = lint_text("（ 例1）と（ 例）", &config, true).unwrap();
    assert_eq!(report.fixed.as_deref(), Some("（ 例1）と（例）"));
    assert!(report.messages.is_empty());
}

#[test]
fn allow_does_not_silence_rules_about_sentences() {
    let mut config = rule_config("sentence-length", options(json!({"max": 5})));
    config.allow = vec!["あいうえお".into()];
    assert_eq!(rules_of("あいうえおかきくけこ。", &config).len(), 1);
}

#[test]
fn comments_switch_rules_off() {
    let config = forbid("等", Severity::Error);
    let off = |comment: &str| places(&format!("等 {comment}\n\n等\n"), &config);
    assert_eq!(off("<!-- puzzle-lint-disable-line -->"), ["3:1 forbid"]);
    assert_eq!(
        off("<!-- puzzle-lint-disable-line prh, forbid -->"),
        ["3:1 forbid"]
    );
    assert_eq!(off("<!-- puzzle-lint-disable-line prh -->").len(), 2);
    assert_eq!(off("`<!-- puzzle-lint-disable-line -->`").len(), 2);

    let text = "等\n\n<!-- puzzle-lint-disable -->\n\n等\n\n<!-- puzzle-lint-enable prh -->\n\n等\n\n<!-- puzzle-lint-enable forbid -->\n\n等\n";
    assert_eq!(places(text, &config), ["1:1 forbid", "13:1 forbid"]);
    let text = "<!-- puzzle-lint-disable forbid -->\n\n等\n\n<!-- puzzle-lint-enable -->\n\n等\n";
    assert_eq!(places(text, &config), ["7:1 forbid"]);
}

#[test]
fn a_switched_off_line_is_not_fixed_and_the_comment_is_not_counted() {
    let text = "（ 例） <!-- puzzle-lint-disable-line ja-spacing/ja-no-space-around-parentheses -->\n\n（ 例）\n";
    let report = lint_text(text, &spacing(), true).unwrap();
    let fixed = report.fixed.unwrap();
    assert!(fixed.starts_with("（ 例） <!--"), "{fixed}");
    assert!(fixed.ends_with("（例）\n"), "{fixed}");

    let config = rule_config("sentence-length", options(json!({"max": 10})));
    assert!(
        rules_of(
            "短い文 <!-- puzzle-lint-disable-line prh -->です。",
            &config
        )
        .is_empty()
    );
}

#[test]
fn severity_keeps_the_preset_options_and_decides_the_failure() {
    let mut config = LintConfig {
        presets: vec![Preset::JaTechnicalWriting],
        ..LintConfig::default()
    };
    for rule in ["max-ten", "no-mix-dearu-desumasu", "no-doubled-conjunction"] {
        config
            .rules
            .insert(rule.into(), RuleSetting::Enabled(false));
    }
    let only = |rule: &str, value: Value| {
        // `max-comma` is 4 on its own and 3 in the preset.
        LintConfig {
            presets: Vec::new(),
            rules: [(rule.to_string(), options(value))].into(),
            ..config.clone()
        }
    };
    let text = "a, b, c, d, e.";
    let own = lint_text(
        text,
        &only("max-comma", json!({"severity": "warning"})),
        false,
    )
    .unwrap();
    assert!(own.messages.is_empty());
    let strict = json!({"max": 3, "severity": "warning"});
    let report = lint_text(text, &only("max-comma", strict), false).unwrap();
    assert_eq!(report.messages[0].severity, Severity::Warning);

    let report = puzzle_lint::LintReport {
        files: vec![report],
        ..Default::default()
    };
    assert!(report.failure().is_none());
    assert_eq!((report.error_count(), report.warning_count()), (0, 1));
    let shown = stylish(&report, false);
    assert!(shown.contains("  warning  "), "{shown}");
    assert!(
        shown.contains("1 problem (0 errors, 1 warning, 0 infos)"),
        "{shown}"
    );

    let bad = lint_text("a", &only("max-comma", json!({"severity": "info"})), false).unwrap_err();
    assert_eq!(bad.iter().next().unwrap().code, codes::E_CONFIG_SCHEMA);
}

#[test]
fn a_rule_severity_goes_before_the_one_of_an_entry() {
    let mut config = forbid("等", Severity::Error);
    config
        .rules
        .insert("forbid".into(), options(json!({"severity": "warning"})));
    let report = lint_text("等", &config, false).unwrap();
    assert_eq!(report.messages[0].severity, Severity::Warning);
}

#[test]
fn overrides_replace_the_same_rule_under_another_name() {
    let mut config = forbid("等", Severity::Error);
    config.presets = vec![Preset::Links];
    assert!(config.uses("link-heading"));
    config
        .rules
        .insert("links/link-heading".into(), RuleSetting::Enabled(true));
    config.override_rules(
        &[
            ("link-heading".to_string(), RuleSetting::Enabled(false)),
            ("forbid".to_string(), RuleSetting::Enabled(false)),
        ]
        .into(),
    );
    assert!(!config.uses("link-heading"));
    assert!(!config.uses("forbid"));
    assert!(config.uses("link-file"));
}

#[test]
fn links_that_lead_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.md");
    std::fs::write(dir.path().join("b c.md"), "").unwrap();
    let text = "[1](b%20c.md#x) [2](missing.md?q#y) [3](/abs.md) [4](mailto:a@example.com) [5](#gone)\n\n[include](gone.md)\n\n[6][r] https://dead.example/#top\n\n[r]: other.md\n\n[7](%2F)\n\n語 [8][r] [9](#gone)\n";
    std::fs::write(&path, text).unwrap();
    let broken = |id: &str, suggestion: Option<&str>, line| BrokenHeading {
        id: id.into(),
        suggestion: suggestion.map(Into::into),
        line,
        column: 1,
    };
    let config = LintConfig {
        presets: vec![Preset::Links],
        broken_headings: [(
            path.clone(),
            vec![
                broken("gone", Some("1-gone"), 1),
                broken("by-ref", None, 5),
                // The same target again, as `[8][ref]` in another line would be.
                BrokenHeading {
                    column: 3,
                    ..broken("gone", None, 11)
                },
                BrokenHeading {
                    column: 3,
                    ..broken("other", None, 11)
                },
            ],
        )]
        .into(),
        dead_urls: [(
            "https://dead.example/".to_string(),
            DeadUrl {
                reason: "HTTP 503".into(),
                severity: Severity::Warning,
            },
        )]
        .into(),
        ..LintConfig::default()
    };
    let report = lint(std::slice::from_ref(&path), &config, false);
    let found: Vec<String> = report.files[0]
        .messages
        .iter()
        .map(|m| format!("{}:{} {}: {}", m.line, m.column, m.rule, m.message))
        .collect();
    assert_eq!(
        found,
        [
            "1:17 links/link-file: link target `missing.md` does not exist",
            "1:76 links/link-heading: link target `#gone` does not exist; did you mean `#1-gone`?",
            "5:1 links/link-heading: link target `#by-ref` does not exist",
            "5:8 links/link-url: https://dead.example/ did not answer: HTTP 503",
            "7:1 links/link-file: link target `other.md` does not exist",
            "9:1 links/link-file: link target `%2F` does not exist",
            "11:3 links/link-heading: link target `#other` does not exist",
            "11:10 links/link-heading: link target `#gone` does not exist; did you mean `#1-gone`?",
        ]
    );
    assert_eq!(report.error_count(), 7);
    assert_eq!(
        puzzle_lint::external_urls(&[path])
            .into_iter()
            .collect::<Vec<_>>(),
        ["https://dead.example/"]
    );
}

fn english() -> LintConfig {
    LintConfig {
        presets: vec![Preset::En],
        ..LintConfig::default()
    }
}

#[test]
fn english_rules_find_sure_mistakes() {
    let text = "We recieve the the frame.\n\nIt is a error to wait an long time.\n";
    let report = lint_text(text, &english(), false).unwrap();
    let found: Vec<String> = report
        .messages
        .iter()
        .map(|m| format!("{}:{} {}: {}", m.line, m.column, m.rule, m.message))
        .collect();
    assert_eq!(
        found[1..],
        [
            "1:16 en/en-repeated-word: \"the\" is repeated",
            "3:7 en/en-article: use \"an\" before \"error\"",
            "3:23 en/en-article: use \"a\" before \"long\"",
        ]
    );
    assert!(
        found[0].starts_with(
            "1:4 en/en-spelling: \"recieve\" is not in the dictionary; did you mean \"receive\""
        ),
        "{}",
        found[0]
    );
    let mut allowed = english();
    allowed.allow = vec!["recieve".into()];
    assert!(!rules_of(text, &allowed).contains(&"en/en-spelling".to_string()));
    assert!(rules_of(text, &LintConfig::default()).is_empty());
}

#[test]
fn english_rules_leave_right_and_unknown_text_alone() {
    for text in [
        // Both spellings, sounds, names and abbreviations.
        "The colour and the color of a unit, a user, an hour, a one-time key and an honest answer.",
        "A FIFO of an MCU had had that that value for a while.",
        "Option a is right and Type A error handling stays.",
        // Not text to check.
        "Run `recieve` with foo.recieve, a/recieve, --recieve and x_recieve as shown &nbsp; here.",
        "See https://recieve.example/recieve for the rest of it.",
        // Japanese, and cells with IDs only.
        "設定 recieve the the value of it を読む。",
        "| ITEM-A-1, ITEM-A-2 | Recieve |\n| --- | --- |\n| recieve | x |",
        "Don't trust the users' own word's meaning.",
    ] {
        let report = lint_text(text, &english(), false).unwrap();
        assert!(report.messages.is_empty(), "{text}: {:?}", report.messages);
    }
    // A table cell with a sentence is text.
    let text = "| a |\n| --- |\n| We recieve one more frame |\n";
    assert_eq!(rules_of(text, &english()), ["en/en-spelling"]);
}
