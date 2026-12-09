//! Building the rules from a configuration and running them over files.

use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};

use crate::catalog::{self, Enabled};
use crate::config::LintConfig;
use crate::doc::Doc;
use crate::fixer::{self, Fix};
use crate::morph::Morph;
use crate::report::{FileReport, LintReport, Message};
use crate::rules::prh::Prh;
use crate::rules::{
    ArabicKanjiNumbers, Ctx, HalfAndFullWidth, KatakanaSpace, MaxComma, MaxKanjiContinuousLen,
    MaxTen, NoAbusage, NoDoubleNegativeJa, NoDoubledConjunction, NoDoubledConjunctiveParticleGa,
    NoDoubledJoshi, NoDroppingTheRa, NoExclamationQuestionMark, NoHankakuKana,
    NoInvalidControlCharacter, NoMixDearuDesumasu, NoMixedPeriod, NoNfd, NoRedundantExpression,
    NoSpaceAroundParentheses, NoSpaceBetweenFullWidth, NoSuccessiveWord, NoUnmatchedPair,
    NoWeakPhrase, NoZeroWidthSpaces, Rule, SectionRefs, SentenceLength, SpaceAfterMark,
    SpaceAround, UnnaturalAlphabet, Violation,
};
use crate::text::LineIndex;

/// The rules a configuration switches on, ready to run.
pub struct Linter {
    rules: Vec<Box<dyn Rule>>,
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
    /// compiled (`E_LINT_DICTIONARY`) and rule options that are not valid
    /// (`E_CONFIG_SCHEMA`).
    pub fn new(config: &LintConfig) -> Result<Self, Diagnostics> {
        let selection = catalog::select(config);
        let mut errors = Diagnostics::new();
        let mut rules: Vec<Box<dyn Rule>> = Vec::new();
        for enabled in &selection.enabled {
            match build(enabled, config) {
                Ok(rule) => rules.push(rule),
                Err(diagnostic) => errors.push(diagnostic),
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
                messages: Self::messages(text, self.rules.iter(), morph.as_ref()),
                fixed: None,
                applied: Vec::new(),
            };
        }
        let mut current = text.to_string();
        let mut applied = Vec::new();
        for rule in self.rules.iter().filter(|r| r.fixable()) {
            let doc = Doc::parse(&current);
            let violations = run(rule.as_ref(), &doc, morph.as_ref());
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
                applied.push(message(rule.as_ref(), v, &current, &lines));
            }
            current = next;
        }
        let messages = Self::messages(&current, self.rules.iter(), morph.as_ref());
        FileReport {
            path: path.to_path_buf(),
            messages,
            fixed: (current != text).then_some(current),
            applied,
        }
    }

    fn messages<'a>(
        text: &str,
        rules: impl Iterator<Item = &'a Box<dyn Rule>>,
        morph: Option<&Morph>,
    ) -> Vec<Message> {
        let doc = Doc::parse(text);
        let lines = LineIndex::new(text);
        let mut found: Vec<(usize, Message)> = Vec::new();
        for rule in rules {
            for v in run(rule.as_ref(), &doc, morph) {
                found.push((v.index, message(rule.as_ref(), &v, text, &lines)));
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

fn run(rule: &dyn Rule, doc: &Doc, morph: Option<&Morph>) -> Vec<Violation> {
    let mut out = Vec::new();
    rule.check(&Ctx { doc, morph }, &mut out);
    out
}

fn message(rule: &dyn Rule, v: &Violation, text: &str, lines: &LineIndex) -> Message {
    let (line, column) = lines.position(text, v.index);
    Message {
        rule: rule.name().to_string(),
        message: v.message.clone(),
        line,
        column,
        fixable: v.fix.is_some(),
    }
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
