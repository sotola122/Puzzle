//! The rule IDs Puzzle accepts: the 35 of md-docs and Puzzle's own.

use crate::config::{LintConfig, Preset, RuleSetting};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    JaSpacing,
    JaTechnicalWriting,
    Prh,
    Own,
    Forbid,
    En,
    Links,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RuleInfo {
    pub id: &'static str,
    pub group: Group,
    /// Whether the rule reads morphemes, so it needs the dictionary.
    pub needs_dictionary: bool,
    /// Whether `[lint] allow` silences it. Not for rules about a sentence, a
    /// paragraph or a link, where one allowed word says nothing.
    pub allow: bool,
}

const fn info(id: &'static str, group: Group) -> RuleInfo {
    RuleInfo {
        id,
        group,
        needs_dictionary: false,
        allow: true,
    }
}

/// A rule that reads morphemes.
const fn dict(id: &'static str, group: Group) -> RuleInfo {
    RuleInfo {
        id,
        group,
        needs_dictionary: true,
        allow: true,
    }
}

/// `info` for a rule that `[lint] allow` does not silence.
const fn whole(info: RuleInfo) -> RuleInfo {
    RuleInfo {
        allow: false,
        ..info
    }
}

/// In the order textlint runs them: `prh` first (textlint runs standalone
/// rules before the rules of presets), then the `ja-spacing` preset's order,
/// then the `ja-technical-writing` preset's order, then the own rules. The
/// order decides which fix applies first.
pub(crate) const CATALOG: [RuleInfo; 42] = [
    info("prh", Group::Prh),
    info("forbid", Group::Forbid),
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
    whole(info("sentence-length", Group::JaTechnicalWriting)),
    whole(info("max-comma", Group::JaTechnicalWriting)),
    whole(dict("max-ten", Group::JaTechnicalWriting)),
    info("max-kanji-continuous-len", Group::JaTechnicalWriting),
    whole(dict("no-mix-dearu-desumasu", Group::JaTechnicalWriting)),
    whole(info("ja-no-mixed-period", Group::JaTechnicalWriting)),
    info("arabic-kanji-numbers", Group::JaTechnicalWriting),
    whole(dict("no-doubled-conjunction", Group::JaTechnicalWriting)),
    whole(dict(
        "no-doubled-conjunctive-particle-ga",
        Group::JaTechnicalWriting,
    )),
    dict("no-double-negative-ja", Group::JaTechnicalWriting),
    whole(dict("no-doubled-joshi", Group::JaTechnicalWriting)),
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
    whole(info("no-unmatched-pair", Group::JaTechnicalWriting)),
    info("no-zero-width-spaces", Group::JaTechnicalWriting),
    whole(info("validate-section-refs", Group::Own)),
    info("en-spelling", Group::En),
    info("en-repeated-word", Group::En),
    info("en-article", Group::En),
    whole(info("link-heading", Group::Links)),
    whole(info("link-file", Group::Links)),
    whole(info("link-url", Group::Links)),
];

impl RuleInfo {
    /// The ID as textlint prints it: `ja-spacing/<id>` for preset rules.
    pub(crate) fn qualified(&self) -> String {
        match self.group {
            Group::JaSpacing => format!("ja-spacing/{}", self.id),
            Group::JaTechnicalWriting => format!("ja-technical-writing/{}", self.id),
            Group::En => format!("en/{}", self.id),
            Group::Links => format!("links/{}", self.id),
            Group::Prh | Group::Own | Group::Forbid => self.id.to_string(),
        }
    }
}

/// Drops the group and package prefixes from a rule key.
pub(crate) fn normalize_key(key: &str) -> &str {
    let key = key.trim();
    let key = key.strip_prefix("@textlint-rule/").unwrap_or(key);
    let key = key.strip_prefix("textlint-rule-").unwrap_or(key);
    for prefix in [
        "preset-ja-spacing/",
        "ja-spacing/",
        "preset-ja-technical-writing/",
        "ja-technical-writing/",
        "en/",
        "links/",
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
    /// The `severity` written with the options, not checked yet.
    pub severity: Option<Value>,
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
            Group::Forbid => !config.forbid.is_empty(),
            Group::En => config.presets.contains(&Preset::En),
            Group::Links if info.id == "link-url" => !config.dead_urls.is_empty(),
            Group::Links => config.presets.contains(&Preset::Links),
        };
        let mut severity = None;
        // `true` and no setting mean the preset's options when the preset is
        // on, else the rule's own defaults.
        let options = match setting {
            Some(RuleSetting::Enabled(false)) if info.group != Group::Own => continue,
            Some(RuleSetting::Options(map)) => {
                let mut map = map.clone();
                severity = map.remove("severity");
                // Only a severity means `true`: the options stay the preset's.
                if !map.is_empty() || severity.is_none() {
                    Some(map)
                } else if preset_on {
                    preset_defaults(info.id)
                } else {
                    None
                }
            }
            Some(RuleSetting::Enabled(_)) | None if preset_on => preset_defaults(info.id),
            Some(RuleSetting::Enabled(_)) => None,
            None => continue,
        };
        enabled.push(Enabled {
            info,
            options,
            severity,
        });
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
