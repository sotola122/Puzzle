//! Building the rules from a configuration and running them over files.

use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Severity, Span, codes};

use crate::catalog::{self, Enabled, RuleInfo};
use crate::config::LintConfig;
use crate::doc::Doc;
use crate::fixer::{self, Fix};
use crate::jsre;
use crate::morph::Morph;
use crate::report::{FileReport, LintReport, Message};
use crate::rules::prh::Prh;
use crate::rules::{
    ArabicKanjiNumbers, Ctx, EnArticle, EnRepeatedWord, EnSpelling, Forbid, HalfAndFullWidth,
    KatakanaSpace, LinkFile, LinkHeading, LinkUrl, MaxComma, MaxKanjiContinuousLen, MaxTen,
    NoAbusage, NoDoubleNegativeJa, NoDoubledConjunction, NoDoubledConjunctiveParticleGa,
    NoDoubledJoshi, NoDroppingTheRa, NoExclamationQuestionMark, NoHankakuKana,
    NoInvalidControlCharacter, NoMixDearuDesumasu, NoMixedPeriod, NoNfd, NoRedundantExpression,
    NoSpaceAroundParentheses, NoSpaceBetweenFullWidth, NoSuccessiveWord, NoUnmatchedPair,
    NoWeakPhrase, NoZeroWidthSpaces, Rule, SectionRefs, SentenceLength, SpaceAfterMark,
    SpaceAround, UnnaturalAlphabet, Violation,
};
use crate::suppress::Suppressions;
use crate::text::LineIndex;

/// A rule that is on.
struct Active {
    rule: Box<dyn Rule>,
    info: RuleInfo,
    severity: Severity,
}

/// A parsed text, with the parts of it where findings do not count.
struct Page<'a> {
    path: &'a Path,
    doc: Doc<'a>,
    /// The byte ranges `[lint] allow` matches.
    allowed: Vec<(usize, usize)>,
    suppressions: Suppressions,
}

impl Page<'_> {
    fn allows(&self, v: &Violation) -> bool {
        self.allowed.iter().any(|&(start, end)| {
            (start..end).contains(&v.index)
                || v.fix
                    .as_ref()
                    .is_some_and(|fix| start < fix.end && fix.start < end)
        })
    }
}

/// The rules a configuration switches on, ready to run.
pub struct Linter {
    rules: Vec<Active>,
    allow: Vec<fancy_regex::Regex>,
    /// The analyzer, when a rule that reads morphemes is on.
    tokenizer: Option<std::sync::Arc<vibrato::Tokenizer>>,
    /// Warnings about the configuration: rules that cannot run.
    pub warnings: Diagnostics,
}

impl std::fmt::Debug for Linter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Linter")
            .field("rules", &self.rules.len())
            .finish_non_exhaustive()
    }
}

impl Linter {
    /// Builds the rules. Errors are a dictionary that cannot be read or
    /// compiled (`E_LINT_DICTIONARY`) and rule options or patterns that are
    /// not valid (`E_CONFIG_SCHEMA`).
    pub fn new(config: &LintConfig) -> Result<Self, Diagnostics> {
        let selection = catalog::select(config);
        let mut errors = Diagnostics::new();
        let mut rules: Vec<Active> = Vec::new();
        for enabled in &selection.enabled {
            match activate(enabled, config) {
                Ok(active) => rules.extend(active),
                Err(diagnostic) => errors.push(diagnostic),
            }
        }
        let mut allow = Vec::new();
        for (n, pattern) in config.allow.iter().enumerate() {
            match jsre::pattern_regex(pattern) {
                Ok(regex) => allow.push(regex),
                Err(e) => errors.push(Diagnostic::new(
                    codes::E_CONFIG_SCHEMA,
                    format!("[lint] allow[{n}]: {e}"),
                )),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let needing: Vec<&str> = selection
            .enabled
            .iter()
            .filter(|e| e.info.needs_dictionary)
            .map(|e| e.info.id)
            .collect();
        let tokenizer = if needing.is_empty() {
            None
        } else {
            let Some(path) = &config.dictionary else {
                return Err(Diagnostic::new(
                    codes::E_LINT_DICTIONARY,
                    format!(
                        "no morphological analysis dictionary is set, which these rules need: {}",
                        needing.join(", ")
                    ),
                )
                .with_hint(
                    "set `[lint] dictionary` to a vibrato-compiled IPADIC (system.dic or system.dic.zst)",
                )
                .into());
            };
            match crate::morph::load_tokenizer(path) {
                Ok(tokenizer) => Some(tokenizer),
                Err(message) => {
                    return Err(Diagnostic::new(codes::E_LINT_DICTIONARY, message).into());
                }
            }
        };
        let mut warnings = Diagnostics::new();
        for name in selection.unknown {
            warnings.push(Diagnostic::new(
                codes::W_LINT_RULE_UNAVAILABLE,
                format!("unknown lint rule `{name}`, ignored"),
            ));
        }
        Ok(Self {
            rules,
            allow,
            tokenizer,
            warnings,
        })
    }

    /// Lints one text. With `fix`, runs the rules that can repair one after
    /// the other, each on the text the one before left, then reports what
    /// remains in the result.
    pub fn check_text(&self, path: &Path, text: &str, fix: bool) -> FileReport {
        let morph = self.tokenizer.as_deref().map(Morph::new);
        if !fix {
            return FileReport {
                path: path.to_path_buf(),
                messages: self.messages(path, text, morph.as_ref()),
                fixed: None,
                applied: Vec::new(),
            };
        }
        let mut current = text.to_string();
        let mut applied = Vec::new();
        for active in self.rules.iter().filter(|a| a.rule.fixable()) {
            let violations = run(active, &self.page(path, &current), morph.as_ref());
            let fixes: Vec<(usize, Fix)> = violations
                .iter()
                .enumerate()
                .filter_map(|(i, v)| v.fix.clone().map(|f| (i, f)))
                .collect();
            let (next, done) = fixer::apply(
                &current,
                &fixes.iter().map(|(_, f)| f.clone()).collect::<Vec<_>>(),
            );
            let lines = LineIndex::new(&current);
            for d in done {
                let v = &violations[fixes[d].0];
                applied.push(message(active, v, &current, &lines));
            }
            current = next;
        }
        let messages = self.messages(path, &current, morph.as_ref());
        FileReport {
            path: path.to_path_buf(),
            messages,
            fixed: (current != text).then_some(current),
            applied,
        }
    }

    fn page<'a>(&self, path: &'a Path, text: &'a str) -> Page<'a> {
        let doc = Doc::parse(text);
        Page {
            path,
            allowed: jsre::match_ranges(text, &self.allow),
            suppressions: Suppressions::of(&doc),
            doc,
        }
    }

    fn messages(&self, path: &Path, text: &str, morph: Option<&Morph>) -> Vec<Message> {
        let page = self.page(path, text);
        let lines = LineIndex::new(text);
        let mut found: Vec<(usize, Message)> = Vec::new();
        for active in &self.rules {
            for v in run(active, &page, morph) {
                found.push((v.index, message(active, &v, text, &lines)));
            }
        }
        // Of messages with the same position and text, only the last one
        // stays, whichever rule it is from (textlint's duplicate filter).
        let keep: Vec<bool> = (0..found.len())
            .map(|i| {
                !found[i + 1..]
                    .iter()
                    .any(|(index, m)| *index == found[i].0 && m.message == found[i].1.message)
            })
            .collect();
        let mut keep = keep.into_iter();
        found.retain(|_| keep.next().unwrap_or(true));
        // By position; the order of the rules breaks ties.
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, m)| m).collect()
    }
}

/// The findings of one rule that count.
fn run(active: &Active, page: &Page, morph: Option<&Morph>) -> Vec<Violation> {
    let mut out = Vec::new();
    let ctx = Ctx {
        path: page.path,
        doc: &page.doc,
        morph,
    };
    active.rule.check(&ctx, &mut out);
    out.retain(|v| {
        let allowed = active.info.allow && page.allows(v);
        let switched_off = page.suppressions.covers(active.info.id, v.index);
        !allowed && !switched_off
    });
    out
}

fn message(active: &Active, v: &Violation, text: &str, lines: &LineIndex) -> Message {
    let (line, column) = lines.position(text, v.index);
    Message {
        rule: active.rule.name().to_string(),
        severity: active.severity,
        message: v.message.clone(),
        line,
        column,
        fixable: v.fix.is_some(),
    }
}

/// The rule with its severity. `forbid` gives one for each entry, and
/// `link-url` one for each severity of its URLs; a `severity` written in
/// `[lint.rules]` goes before those.
fn activate(enabled: &Enabled, config: &LintConfig) -> Result<Vec<Active>, Diagnostic> {
    let info = enabled.info;
    let severity = match &enabled.severity {
        None => None,
        Some(value) => match value.as_str() {
            Some("error") => Some(Severity::Error),
            Some("warning") => Some(Severity::Warning),
            _ => {
                return Err(Diagnostic::new(
                    codes::E_CONFIG_SCHEMA,
                    format!(
                        "[lint.rules] {}: severity must be \"error\" or \"warning\", got {value}",
                        info.id
                    ),
                ));
            }
        },
    };
    let rules: Vec<(Box<dyn Rule>, Severity)> = match info.id {
        "forbid" => config
            .forbid
            .iter()
            .enumerate()
            .map(|(n, entry)| {
                let rule =
                    Forbid::new(info.qualified(), &entry.pattern, &entry.message).map_err(|e| {
                        Diagnostic::new(
                            codes::E_CONFIG_SCHEMA,
                            format!("[lint] forbid[{n}].pattern: {e}"),
                        )
                    })?;
                Ok((Box::new(rule) as Box<dyn Rule>, entry.severity))
            })
            .collect::<Result<_, Diagnostic>>()?,
        "link-url" => [Severity::Error, Severity::Warning]
            .into_iter()
            .map(|level| {
                let dead = config
                    .dead_urls
                    .iter()
                    .filter(|(_, dead)| dead.severity == level)
                    .map(|(url, dead)| (url.clone(), dead.clone()))
                    .collect();
                let rule: Box<dyn Rule> = Box::new(LinkUrl::new(info.qualified(), dead));
                (rule, level)
            })
            .collect(),
        _ => vec![(build(enabled, config)?, Severity::Error)],
    };
    Ok(rules
        .into_iter()
        .map(|(rule, own)| Active {
            rule,
            info,
            severity: severity.unwrap_or(own),
        })
        .collect())
}

fn build(enabled: &Enabled, config: &LintConfig) -> Result<Box<dyn Rule>, Diagnostic> {
    let name = enabled.info.qualified();
    let options = enabled.options.as_ref();
    let schema = |message: String| {
        Diagnostic::new(
            codes::E_CONFIG_SCHEMA,
            format!("[lint.rules] {}: {message}", enabled.info.id),
        )
    };
    Ok(match enabled.info.id {
        "ja-nakaguro-or-halfwidth-space-between-katakana" => Box::new(KatakanaSpace::new(name)),
        "ja-no-space-around-parentheses" => Box::new(NoSpaceAroundParentheses::new(name)),
        "ja-no-space-between-full-width" => Box::new(NoSpaceBetweenFullWidth::new(name)),
        "ja-space-between-half-and-full-width" => {
            Box::new(HalfAndFullWidth::new(name, options).map_err(schema)?)
        }
        "ja-space-after-exclamation" => Box::new(SpaceAfterMark::exclamation(name)),
        "ja-space-after-question" => Box::new(SpaceAfterMark::question(name)),
        "ja-space-around-code" => Box::new(SpaceAround::code(name, options)),
        "ja-space-around-emphasis" => Box::new(SpaceAround::emphasis(name, options)),
        "ja-space-around-link" => Box::new(SpaceAround::link(name, options)),
        "ja-space-around-strong" => Box::new(SpaceAround::strong(name, options)),
        "prh" => Box::new(
            Prh::new(name, &config.prh, options)
                .map_err(|e| Diagnostic::new(codes::E_LINT_DICTIONARY, e))?,
        ),
        "validate-section-refs" => Box::new(SectionRefs::new()),
        "sentence-length" => Box::new(SentenceLength::new(name, options).map_err(schema)?),
        "max-comma" => Box::new(MaxComma::new(name, options)),
        "max-ten" => Box::new(MaxTen::new(name, options)),
        "max-kanji-continuous-len" => Box::new(MaxKanjiContinuousLen::new(name, options)),
        "no-nfd" => Box::new(NoNfd::new(name)),
        "no-exclamation-question-mark" => {
            Box::new(NoExclamationQuestionMark::new(name, options).map_err(schema)?)
        }
        "no-hankaku-kana" => Box::new(NoHankakuKana::new(name)),
        "no-invalid-control-character" => Box::new(NoInvalidControlCharacter::new(name, options)),
        "no-unmatched-pair" => Box::new(NoUnmatchedPair::new(name)),
        "no-zero-width-spaces" => Box::new(NoZeroWidthSpaces::new(name)),
        "no-mix-dearu-desumasu" => {
            Box::new(NoMixDearuDesumasu::new(name, options).map_err(schema)?)
        }
        "ja-no-mixed-period" => Box::new(NoMixedPeriod::new(name, options)),
        "arabic-kanji-numbers" => Box::new(ArabicKanjiNumbers::new(name)),
        "no-doubled-conjunction" => Box::new(NoDoubledConjunction::new(name)),
        "no-doubled-conjunctive-particle-ga" => {
            Box::new(NoDoubledConjunctiveParticleGa::new(name, options))
        }
        "no-double-negative-ja" => Box::new(NoDoubleNegativeJa::new(name)),
        "no-doubled-joshi" => Box::new(NoDoubledJoshi::new(name, options).map_err(schema)?),
        "no-dropping-the-ra" => Box::new(NoDroppingTheRa::new(name)),
        "ja-no-weak-phrase" => Box::new(NoWeakPhrase::new(name)),
        "ja-no-successive-word" => Box::new(NoSuccessiveWord::new(name, options).map_err(schema)?),
        "ja-no-abusage" => Box::new(NoAbusage::new(name).map_err(schema)?),
        "ja-no-redundant-expression" => {
            Box::new(NoRedundantExpression::new(name, options).map_err(schema)?)
        }
        "ja-unnatural-alphabet" => Box::new(UnnaturalAlphabet::new(name, options).map_err(schema)?),
        "en-spelling" => Box::new(EnSpelling::new(name)),
        "en-repeated-word" => Box::new(EnRepeatedWord::new(name)),
        "en-article" => Box::new(EnArticle::new(name)),
        "link-heading" => Box::new(LinkHeading::new(name, &config.broken_headings)),
        "link-file" => Box::new(LinkFile::new(name)),
        other => unreachable!("rule `{other}` is in the catalog but not built"),
    })
}

/// Lints files from disk. With `fix` the repaired text is returned in each
/// [`FileReport`]; nothing is written.
pub fn lint(files: &[PathBuf], config: &LintConfig, fix: bool) -> LintReport {
    let mut report = LintReport::default();
    let linter = match Linter::new(config) {
        Ok(linter) => linter,
        Err(errors) => {
            report.diagnostics = errors;
            return report;
        }
    };
    report.diagnostics.extend(linter.warnings.clone());
    for path in files {
        match std::fs::read_to_string(path) {
            Ok(text) => report.files.push(linter.check_text(path, &text, fix)),
            Err(e) => report.diagnostics.push(
                Diagnostic::new(codes::E_LINT_FAILURE, format!("cannot read file: {e}")).with_span(
                    Span {
                        file: path.clone(),
                        line: 1,
                        column: 1,
                    },
                ),
            ),
        }
    }
    report
}
