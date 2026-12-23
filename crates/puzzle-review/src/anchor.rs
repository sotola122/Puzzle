//! Where a comment is: the quoted text, what is around it, and how both are found again when
//! the document has changed.
//!
//! Offsets and lengths count UTF-16 units of [`PageText::text`], as the browser does. Nothing
//! is matched by similarity: a comment goes to a place only when the text says so, and is
//! `lost` otherwise. A comment at the wrong sentence is worse than one without a place.

use std::collections::BTreeSet;

use puzzle_html::{PageText, TextBlock};
use serde::{Deserialize, Serialize};

/// How much text next to the quote is kept.
const NEAR: usize = 32;
/// How much text outside the block of the quote is kept.
const OUTSIDE: usize = 64;
/// The shortest text on one side that says anything.
const SHORTEST: usize = 8;
/// The part of `prefix` and `suffix` that is tried alone. With 8 a renumbered table gave
/// another row.
const CLOSE: usize = 16;
/// The shortest quote that is searched for on its own.
const LONG_QUOTE: usize = 20;
/// The longest text that a block may have become.
const BLOCK_LIMIT: usize = 2000;
/// The longest quote.
pub const MAX_QUOTE: usize = 2000;

/// The text a comment is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    /// The text the reviewer selected. It never changes.
    pub quote: String,
    /// The heading before the quote.
    pub heading: Option<String>,
    pub position: Position,
    /// What the text is now, when it is not the quote any more; empty when it was removed.
    pub current: Option<String>,
    /// The source lines of the text; none in a footnote.
    pub sources: Vec<SourceRange>,
    /// The element of the design model the text shows.
    pub element: Option<ModelElement>,
    prefix: String,
    suffix: String,
    /// The text before and after the block of the quote.
    before: String,
    after: String,
    /// Which of the places with this prefix, quote and suffix it is, and how many there are.
    nth: usize,
    of: usize,
    /// The clues that named this place and no other.
    unique: BTreeSet<Clue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    /// The quote is in the document.
    Found,
    /// The text at its place is another one now.
    Changed,
    /// Its place is not known. The other values are the last ones.
    Lost,
}

/// Lines of a source file, the file relative to the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRange {
    pub file: String,
    pub first: u32,
    pub last: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelElement {
    pub id: String,
    /// `<file>:<line>`.
    pub source: String,
}

/// A way to find the place when the text around the quote is not the same any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Clue {
    /// `prefix` and the quote.
    Prefix,
    /// The quote and `suffix`.
    Suffix,
    /// The quote alone.
    Quote,
    /// The last units of `prefix`, and the quote.
    Prefix16,
    /// The quote, and the first units of `suffix`.
    Suffix16,
    /// What is between `prefix` and `suffix`.
    Gap,
    /// What is between `before` and `after`.
    Block,
}

/// Why a selection cannot have a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionError {
    /// Outside the text, or white space only.
    Empty,
    /// Longer than [`MAX_QUOTE`].
    TooLong,
}

type Range = (usize, usize);

impl Anchor {
    /// The anchor of the text from `start` to `end`, without the white space at its ends.
    pub fn create(page: &PageText, start: usize, end: usize) -> Result<Self, SelectionError> {
        let selected = page.text.get(start..end).ok_or(SelectionError::Empty)?;
        let blank =
            |unit: &&u16| char::from_u32(u32::from(**unit)).is_some_and(char::is_whitespace);
        let lead = selected.iter().take_while(blank).count();
        if lead == selected.len() {
            return Err(SelectionError::Empty);
        }
        let trail = selected.iter().rev().take_while(blank).count();
        let start = char_start(&page.text, start + lead);
        let end = char_end(&page.text, end - trail);
        if end - start > MAX_QUOTE {
            return Err(SelectionError::TooLong);
        }
        let quote = string(&page.text[start..end]);
        Ok(Self::at(page, (start, end), quote, None))
    }

    /// What is around `range`, which now has the text `current` or, when that is `None`, the
    /// quote.
    fn at(page: &PageText, range: Range, quote: String, current: Option<String>) -> Self {
        let text = &page.text;
        let (start, end) = range;
        let first = innermost(&page.blocks, start, |_| true);
        let last = innermost(&page.blocks, end.saturating_sub(1).max(start), |_| true);
        let block_start = first.map_or(start, |b| b.start);
        let block_end = last.map_or(end, |b| b.end);
        let near = &text[char_end(text, start.saturating_sub(NEAR))..start];
        let prefix = string(near);
        let suffix = string(&text[end..char_start(text, (end + NEAR).min(text.len()))]);
        let places = find_all(text, &[near, &text[start..end], &units(&suffix)].concat());
        let mut anchor = Self {
            quote,
            heading: page
                .headings
                .iter()
                .rev()
                .find(|(at, _)| *at <= start)
                .map(|(_, heading)| heading.clone()),
            position: if current.is_some() {
                Position::Changed
            } else {
                Position::Found
            },
            current,
            sources: sources(first, last),
            element: innermost(&page.blocks, start, |b| b.element.is_some())
                .and_then(|b| b.element.clone())
                .map(|(id, source)| ModelElement { id, source }),
            before: string(&text[char_end(text, block_start.saturating_sub(OUTSIDE))..block_start]),
            after: string(
                &text[block_end..char_start(text, (block_end + OUTSIDE).min(text.len()))],
            ),
            nth: places
                .iter()
                .position(|at| at + near.len() == start)
                .unwrap_or(0),
            of: places.len(),
            prefix,
            suffix,
            unique: BTreeSet::new(),
        };
        let parts = Parts::of(&anchor);
        anchor.unique = parts
            .clues()
            .filter(|clue| parts.places(text, *clue) == [range])
            .collect();
        anchor
    }

    /// Where the text is in the page this anchor was made for or last tracked in.
    pub fn range(&self, page: &PageText) -> Option<(usize, usize)> {
        if self.position == Position::Lost {
            return None;
        }
        self.same_surroundings(&page.text, &Parts::of(self)).0
    }

    /// The place with the same text around it, and whether there is none at all with it. All
    /// the places must still be there, or it could be another one of them.
    fn same_surroundings(&self, text: &[u16], parts: &Parts) -> (Option<Range>, bool) {
        let whole = [&parts.prefix[..], &parts.text, &parts.suffix].concat();
        let places = find_all(text, &whole);
        let place = (places.len() == self.of)
            .then(|| places.get(self.nth))
            .flatten()
            .map(|at| at + parts.prefix.len());
        (
            place.map(|start| (start, start + parts.text.len())),
            places.is_empty(),
        )
    }

    /// Finds the text in the page of a new build, and takes over what is around it now: a
    /// text that changes a little each time is followed.
    pub fn track(&mut self, page: &PageText) {
        let Some(range) = self.find(&page.text) else {
            self.position = Position::Lost;
            return;
        };
        let now = string(&page.text[range.0..range.1]);
        let current = (now != self.quote).then_some(now);
        *self = Self::at(page, range, std::mem::take(&mut self.quote), current);
    }

    fn find(&self, text: &[u16]) -> Option<Range> {
        let parts = Parts::of(self);
        let (same, gone) = self.same_surroundings(text, &parts);
        if same.is_some() {
            return same;
        }
        // Each step in turn, the surest first. The clues of one step have to agree.
        let steps: [&[Clue]; 5] = [
            &[Clue::Prefix, Clue::Suffix],
            &[Clue::Quote],
            &[Clue::Prefix16, Clue::Suffix16],
            &[Clue::Gap],
            &[Clue::Block],
        ];
        steps
            .into_iter()
            // One side alone does not tell the places apart when some of them are left.
            .skip(usize::from(!gone))
            .find_map(|step| {
                let places: BTreeSet<Range> = step
                    .iter()
                    .filter(|clue| self.unique.contains(clue))
                    .flat_map(|clue| parts.places(text, *clue))
                    .collect();
                (places.len() == 1)
                    .then(|| places.first().copied())
                    .flatten()
            })
    }
}

/// The texts of an anchor in UTF-16.
struct Parts {
    /// The text at the place: the current one, or the quote.
    text: Vec<u16>,
    prefix: Vec<u16>,
    suffix: Vec<u16>,
    before: Vec<u16>,
    after: Vec<u16>,
}

impl Parts {
    fn of(anchor: &Anchor) -> Self {
        Self {
            text: units(anchor.current.as_ref().unwrap_or(&anchor.quote)),
            prefix: units(&anchor.prefix),
            suffix: units(&anchor.suffix),
            before: units(&anchor.before),
            after: units(&anchor.after),
        }
    }

    /// The clues that have enough text to say something.
    fn clues(&self) -> impl Iterator<Item = Clue> {
        [
            (Clue::Prefix, self.prefix.len() >= SHORTEST),
            (Clue::Suffix, self.suffix.len() >= SHORTEST),
            (Clue::Quote, self.text.len() >= LONG_QUOTE),
            (Clue::Prefix16, self.prefix.len() >= CLOSE),
            (Clue::Suffix16, self.suffix.len() >= CLOSE),
            (
                Clue::Gap,
                self.prefix.len() >= SHORTEST && self.suffix.len() >= SHORTEST,
            ),
            (
                Clue::Block,
                self.before.len() >= SHORTEST && self.after.len() >= SHORTEST,
            ),
        ]
        .into_iter()
        .filter_map(|(clue, enough)| enough.then_some(clue))
    }

    /// Every place in `text` the clue fits.
    fn places(&self, text: &[u16], clue: Clue) -> Vec<Range> {
        let after = |lead: &[u16]| self.quoted(text, lead, &[]);
        let before = |trail: &[u16]| self.quoted(text, &[], trail);
        match clue {
            Clue::Prefix => after(&self.prefix),
            Clue::Suffix => before(&self.suffix),
            Clue::Quote => after(&[]),
            Clue::Prefix16 => after(&self.prefix[self.prefix.len() - CLOSE..]),
            Clue::Suffix16 => before(&self.suffix[..CLOSE]),
            Clue::Gap => between(
                text,
                &self.prefix,
                &self.suffix,
                (4 * self.text.len()).max(400),
            ),
            Clue::Block => between(text, &self.before, &self.after, BLOCK_LIMIT),
        }
    }

    /// The places of the text between `lead` and `trail`.
    fn quoted(&self, text: &[u16], lead: &[u16], trail: &[u16]) -> Vec<Range> {
        find_all(text, &[lead, &self.text, trail].concat())
            .into_iter()
            .map(|at| (at + lead.len(), at + lead.len() + self.text.len()))
            .collect()
    }
}

/// What is between each `lead` and the next `trail`, when that is not longer than `limit`.
fn between(text: &[u16], lead: &[u16], trail: &[u16], limit: usize) -> Vec<Range> {
    let trails = find_all(text, trail);
    find_all(text, lead)
        .into_iter()
        .filter_map(|at| {
            let start = at + lead.len();
            let end = *trails.get(trails.partition_point(|t| *t < start))?;
            (end - start <= limit).then_some((start, end))
        })
        .collect()
}

/// Where `needle` starts in `text`, overlapping places included. Nothing is nowhere.
fn find_all(text: &[u16], needle: &[u16]) -> Vec<usize> {
    if needle.is_empty() {
        return Vec::new();
    }
    text.windows(needle.len())
        .enumerate()
        .filter(|(_, window)| window[0] == needle[0] && *window == needle)
        .map(|(at, _)| at)
        .collect()
}

/// The smallest block with the offset `at` that `wanted` accepts.
fn innermost(
    blocks: &[TextBlock],
    at: usize,
    wanted: impl Fn(&TextBlock) -> bool,
) -> Option<&TextBlock> {
    blocks
        .iter()
        // An inner block comes after the outer one, which can have the same text.
        .rev()
        .filter(|b| (b.start..b.end).contains(&at) && wanted(b))
        .min_by_key(|b| b.end - b.start)
}

/// The source lines from `first` to `last`: one range when both are in one file.
fn sources(first: Option<&TextBlock>, last: Option<&TextBlock>) -> Vec<SourceRange> {
    let mut ranges: Vec<SourceRange> = Vec::new();
    for range in [first, last].into_iter().flatten().filter_map(source_range) {
        match ranges.iter_mut().find(|r| r.file == range.file) {
            Some(known) => {
                known.first = known.first.min(range.first);
                known.last = known.last.max(range.last);
            }
            None => ranges.push(range),
        }
    }
    ranges
}

/// `<file>:<first>-<last>`.
fn source_range(block: &TextBlock) -> Option<SourceRange> {
    let (file, lines) = block.source.rsplit_once(':')?;
    let (first, last) = lines.split_once('-')?;
    Some(SourceRange {
        file: file.to_owned(),
        first: first.parse().ok()?,
        last: last.parse().ok()?,
    })
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Whether `at` is between the two units of one character.
fn splits_char(text: &[u16], at: usize) -> bool {
    at > 0
        && text
            .get(at)
            .is_some_and(|unit| (0xDC00..0xE000).contains(unit))
}

/// `at`, or the start of the character it is inside of.
fn char_start(text: &[u16], at: usize) -> usize {
    at - usize::from(splits_char(text, at))
}

/// `at`, or the end of the character it is inside of.
fn char_end(text: &[u16], at: usize) -> usize {
    at + usize::from(splits_char(text, at))
}

#[cfg(test)]
mod tests;
