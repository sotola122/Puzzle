//! The rules. Each reports violations over a parsed document.

use std::path::Path;

use crate::doc::Doc;
use crate::fixer::Fix;
use crate::morph::Morph;

mod english;
mod exclamation;
mod forbid;
mod full_width;
mod half_full;
mod katakana;
mod links;
mod morpheme_dict;
mod parentheses;
pub(crate) mod prh;
mod section_refs;
mod space_around;
mod tw_chars;
mod tw_misc;
mod tw_pos;
mod tw_sentence;

pub(crate) use english::{EnArticle, EnRepeatedWord, EnSpelling};
pub(crate) use exclamation::SpaceAfterMark;
pub(crate) use forbid::Forbid;
pub(crate) use full_width::NoSpaceBetweenFullWidth;
pub(crate) use half_full::HalfAndFullWidth;
pub(crate) use katakana::KatakanaSpace;
pub use links::external_urls;
pub(crate) use links::{LinkFile, LinkHeading, LinkUrl};
pub(crate) use parentheses::NoSpaceAroundParentheses;
pub(crate) use section_refs::SectionRefs;
pub(crate) use space_around::SpaceAround;
pub(crate) use tw_chars::{
    MaxKanjiContinuousLen, NoExclamationQuestionMark, NoHankakuKana, NoInvalidControlCharacter,
    NoNfd, NoZeroWidthSpaces, UnnaturalAlphabet,
};
pub(crate) use tw_misc::{
    ArabicKanjiNumbers, NoAbusage, NoMixedPeriod, NoRedundantExpression, NoWeakPhrase,
};
pub(crate) use tw_pos::{
    NoDoubleNegativeJa, NoDoubledConjunction, NoDoubledConjunctiveParticleGa, NoDoubledJoshi,
    NoDroppingTheRa, NoMixDearuDesumasu, NoSuccessiveWord,
};
pub(crate) use tw_sentence::{MaxComma, MaxTen, NoUnmatchedPair, SentenceLength};

/// One finding. `index` is a byte offset into the source.
#[derive(Debug, Clone)]
pub(crate) struct Violation {
    pub index: usize,
    pub message: String,
    pub fix: Option<Fix>,
}

/// What a rule is given: the document, and the analyzer when a dictionary is
/// loaded.
pub(crate) struct Ctx<'a, 'd, 't> {
    /// The file; empty for a text without one.
    pub path: &'a Path,
    pub doc: &'a Doc<'d>,
    pub morph: Option<&'a Morph<'t>>,
}

impl<'a, 't> Ctx<'a, '_, 't> {
    /// The analyzer. Only rules that read morphemes call this, and the linter
    /// runs those only when a dictionary is loaded (`catalog`).
    #[allow(
        clippy::expect_used,
        reason = "the linter skips morphological rules when no dictionary is loaded"
    )]
    pub fn morph(&self) -> &'a Morph<'t> {
        self.morph
            .expect("morphological rules run only with a dictionary")
    }
}

pub(crate) trait Rule: Send + Sync {
    /// The ID as textlint prints it.
    fn name(&self) -> &str;
    /// Whether the rule can produce fixes.
    fn fixable(&self) -> bool;
    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>);
}

/// The Japanese characters of textlint's `ja-spacing` rules, as a regex
/// fragment: kanji and the iteration marks, supplementary kanji, kana.
pub(crate) const JAPANESE: &str = "[々〇〻\\u{3400}-\\u{4DBF}\\u{4E00}-\\u{9FFF}\\u{F900}-\\u{FAFF}]|[\\u{20000}-\\u{2FFFF}]|[ぁ-んァ-ヶ]";

/// `isJapaneseChar` of the `ja-space-around-*` rules. It tests one UTF-16
/// unit, so characters outside the BMP never count.
pub(crate) fn is_japanese_unit(c: char) -> bool {
    matches!(c,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
        | 'ぁ'..='ん' | 'ァ'..='ヶ')
}
