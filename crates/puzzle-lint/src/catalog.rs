//! The 35 rule IDs Puzzle accepts.

use crate::config::{LintConfig, Preset, RuleSetting};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    JaSpacing,
    JaTechnicalWriting,
    Prh,
    Own,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RuleInfo {
    pub id: &'static str,
    pub group: Group,
    /// Whether the rule reads morphemes, so it needs the dictionary.
    pub needs_dictionary: bool,
}

const fn info(id: &'static str, group: Group) -> RuleInfo {
    RuleInfo {
        id,
        group,
        needs_dictionary: false,
    }
}

/// A rule that reads morphemes.
const fn dict(id: &'static str, group: Group) -> RuleInfo {
    RuleInfo {
        id,
        group,
        needs_dictionary: true,
    }
}

/// In the order textlint runs them: `prh` first (textlint runs standalone
/// rules before the rules of presets), then the `ja-spacing` preset's order,
/// then the `ja-technical-writing` preset's order, then the own rule. The
/// order decides which fix applies first.
pub(crate) const CATALOG: [RuleInfo; 35] = [
    info("prh", Group::Prh),
    info(
        "ja-nakaguro-or-halfwidth-space-between-katakana",
        Group::JaSpacing,
    ),
    info("ja-no-space-around-parentheses", Group::JaSpacing),
    info("ja-no-space-between-full-width", Group::JaSpacing),
    info("ja-space-between-half-and-full-width", Group::JaSpacing),
    info("ja-space-after-exclamation", Group::JaSpacing),
    info("ja-space-after-question", Group::JaSpacing),
    info("ja-space-around-code", Group::JaSpacing),
    info("ja-space-around-emphasis", Group::JaSpacing),
    info("ja-space-around-link", Group::JaSpacing),
    info("ja-space-around-strong", Group::JaSpacing),
    info("sentence-length", Group::JaTechnicalWriting),
    info("max-comma", Group::JaTechnicalWriting),
    dict("max-ten", Group::JaTechnicalWriting),
    info("max-kanji-continuous-len", Group::JaTechnicalWriting),
    dict("no-mix-dearu-desumasu", Group::JaTechnicalWriting),
    info("ja-no-mixed-period", Group::JaTechnicalWriting),
    info("arabic-kanji-numbers", Group::JaTechnicalWriting),
    dict("no-doubled-conjunction", Group::JaTechnicalWriting),
    dict(
        "no-doubled-conjunctive-particle-ga",
        Group::JaTechnicalWriting,
    ),
    dict("no-double-negative-ja", Group::JaTechnicalWriting),
    dict("no-doubled-joshi", Group::JaTechnicalWriting),
    dict("no-dropping-the-ra", Group::JaTechnicalWriting),
    info("no-nfd", Group::JaTechnicalWriting),
    info("no-exclamation-question-mark", Group::JaTechnicalWriting),
    info("no-hankaku-kana", Group::JaTechnicalWriting),
    info("no-invalid-control-character", Group::JaTechnicalWriting),
    dict("ja-no-weak-phrase", Group::JaTechnicalWriting),
    dict("ja-no-successive-word", Group::JaTechnicalWriting),
    dict("ja-no-abusage", Group::JaTechnicalWriting),
    dict("ja-no-redundant-expression", Group::JaTechnicalWriting),
    info("ja-unnatural-alphabet", Group::JaTechnicalWriting),
    info("no-unmatched-pair", Group::JaTechnicalWriting),
    info("no-zero-width-spaces", Group::JaTechnicalWriting),
    info("validate-section-refs", Group::Own),
];

impl RuleInfo {
    /// The ID as textlint prints it: `ja-spacing/<id>` for preset rules.
    pub(crate) fn qualified(&self) -> String {
        match self.group {
            Group::JaSpacing => format!("ja-spacing/{}", self.id),
            Group::JaTechnicalWriting => format!("ja-technical-writing/{}", self.id),
            Group::Prh | Group::Own => self.id.to_string(),
        }
    }
}

/// Drops textlint's group and package prefixes from a rule key.
pub(crate) fn normalize_key(key: &str) -> &str {
    let key = key.trim();
    let key = key.strip_prefix("@textlint-rule/").unwrap_or(key);
    let key = key.strip_prefix("textlint-rule-").unwrap_or(key);
    for prefix in [
        "preset-ja-spacing/",
        "ja-spacing/",
        "preset-ja-technical-writing/",
        "ja-technical-writing/",
    ] {
        if let Some(rest) = key.strip_prefix(prefix) {
            return rest;
        }
    }
    key
}

/// A rule that is switched on, with its options.
#[derive(Debug, Clone)]
pub(crate) struct Enabled {
    pub info: RuleInfo,
    /// `None` means the default options.
    pub options: Option<Map<String, Value>>,
}

/// The rules that are on for `config`, in catalog order, and the rule keys
/// that are not rule IDs.
pub(crate) struct Selection {
    pub enabled: Vec<Enabled>,
    pub unknown: Vec<String>,
}

pub(crate) fn select(config: &LintConfig) -> Selection {
    // Later duplicates of the same normalized key win.
    let mut settings: Vec<(&str, &RuleSetting)> = Vec::new();
    let mut unknown = Vec::new();
    for (key, setting) in &config.rules {
        let id = normalize_key(key);
        if !CATALOG.iter().any(|r| r.id == id) {
            unknown.push(key.clone());
            continue;
        }
        settings.retain(|(k, _)| *k != id);
        settings.push((id, setting));
    }

    let mut enabled = Vec::new();
    for info in CATALOG {
        let setting = settings
            .iter()
            .find(|(k, _)| *k == info.id)
            .map(|(_, s)| *s);
        let preset_on = match info.group {
            Group::JaSpacing => config.presets.contains(&Preset::JaSpacing),
            Group::JaTechnicalWriting => config.presets.contains(&Preset::JaTechnicalWriting),
            Group::Prh => !config.prh.is_empty(),
            Group::Own => true,
        };
        // `true` and no setting mean the preset's options when the preset is
        // on, else the rule's own defaults.
        let options = match setting {
            Some(RuleSetting::Enabled(false)) if info.group != Group::Own => continue,
            Some(RuleSetting::Options(map)) => Some(map.clone()),
            Some(RuleSetting::Enabled(_)) | None if preset_on => preset_defaults(info.id),
            Some(RuleSetting::Enabled(_)) => None,
            None => continue,
        };
        enabled.push(Enabled { info, options });
    }
    Selection { enabled, unknown }
}

/// The options `textlint-rule-preset-ja-technical-writing` 12.0.2 sets for a
/// rule it enables. Rules it enables with `true` use their own defaults.
fn preset_defaults(id: &str) -> Option<Map<String, Value>> {
    let value = match id {
        "sentence-length" => json!({"max": 100}),
        "max-comma" => json!({"max": 3}),
        "max-ten" => json!({"max": 3}),
        "max-kanji-continuous-len" => json!({"max": 6}),
        "no-mix-dearu-desumasu" => json!({
            "preferInHeader": "", "preferInBody": "ですます", "preferInList": "である", "strict": false
        }),
        "ja-no-mixed-period" => json!({"periodMark": "。"}),
        "no-doubled-joshi" => json!({"min_interval": 1}),
        _ => return None,
    };
    value.as_object().cloned()
}
