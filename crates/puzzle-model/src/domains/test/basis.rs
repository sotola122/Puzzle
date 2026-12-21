//! `<target>#<heading path>` references and their lookup in a document
//! outline (`basis`, `reference`, `coverage[].basis`).
//!
//! Entry points:
//! - [`Outline`] and [`Docs`]: what the test domain needs from the documents.
//!   The integration implements them over `DocIndex` (no copying: an
//!   [`Outline`] hands out borrowed [`HeadingRef`]s).
//! - [`parse`]: split a reference into target and heading chain; `None` is
//!   `E_MODEL_BASIS_FORMAT`.
//! - [`Prepared::new`] + [`find`]: match a chain against an outline
//!   ([`Match::Found`], [`Match::NotFound`], [`Match::Ambiguous`]).
//! - [`chain_label`], [`heading_label`]: the display forms used in messages
//!   and by consumers.
//!
//! Matching compares NFKC-normalized, trimmed texts; the earlier pieces of the
//! chain must be an ordered subsequence of the heading's ancestors. Among
//! several candidates, the one whose complete chain equals the written chain
//! wins.

use crate::text::normalize;

/// One heading (level 2 to 6) of a document outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeadingRef<'a> {
    pub level: u8,
    /// The number as rendered (`3.1.`); empty for an unnumbered heading.
    pub number: &'a str,
    /// The heading text without its number.
    pub text: &'a str,
    /// The nearest preceding shallower heading.
    pub parent: Option<usize>,
}

/// A document outline: the title (first H1) and the headings in document
/// order.
pub(crate) trait Outline {
    fn title(&self) -> &str;
    fn count(&self) -> usize;
    fn heading(&self, index: usize) -> HeadingRef<'_>;
}

impl Outline for crate::docs::Outline {
    fn title(&self) -> &str {
        &self.title
    }

    fn count(&self) -> usize {
        self.headings.len()
    }

    fn heading(&self, index: usize) -> HeadingRef<'_> {
        let heading = &self.headings[index];
        HeadingRef {
            level: heading.level,
            number: &heading.number,
            text: &heading.text,
            parent: heading.parent,
        }
    }
}

/// The answer to "which outline does build target `t` have".
pub(crate) enum DocLookup<'a> {
    /// No build target of that id.
    Unknown,
    /// The target exists but its outline could not be built; the string is
    /// the reason, reported once per target.
    Unreadable(String),
    Ready(&'a dyn Outline),
}

/// Document outlines by build-target id.
pub(crate) trait Docs {
    fn lookup(&self, target: &str) -> DocLookup<'_>;
}

/// A parsed reference: the target and the heading chain (ancestors first,
/// the heading itself last), each piece trimmed and non-empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference<'s> {
    pub target: &'s str,
    /// The heading path as written after `#`, trimmed.
    pub path: &'s str,
    pub chain: Vec<&'s str>,
}

/// Splits `<target>#<heading path>` at the first `#`, and the path at ` > `.
/// `None` when the text has no `#`, or the target, the path or any piece is
/// empty after trimming.
pub(crate) fn parse(text: &str) -> Option<Reference<'_>> {
    let (target, path) = text.split_once('#')?;
    let target = target.trim();
    let path = path.trim();
    if target.is_empty() || path.is_empty() {
        return None;
    }
    let chain: Vec<&str> = path.split(" > ").map(str::trim).collect();
    if chain.iter().any(|piece| piece.is_empty()) {
        return None;
    }
    Some(Reference {
        target,
        path,
        chain,
    })
}

/// An outline's headings in comparison form, built once per document.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    texts: Vec<String>,
    parents: Vec<Option<usize>>,
}

impl Prepared {
    pub(crate) fn new(outline: &dyn Outline) -> Self {
        let count = outline.count();
        let mut texts = Vec::with_capacity(count);
        let mut parents = Vec::with_capacity(count);
        for index in 0..count {
            let heading = outline.heading(index);
            texts.push(normalize(heading.text));
            parents.push(heading.parent);
        }
        Self { texts, parents }
    }

    /// Ancestors of `index`, outermost first.
    fn ancestors(&self, index: usize) -> Vec<usize> {
        let mut chain = Vec::new();
        let mut current = self.parents[index];
        while let Some(parent) = current {
            chain.push(parent);
            current = self.parents[parent];
        }
        chain.reverse();
        chain
    }
}

/// The result of [`find`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Match {
    Found(usize),
    NotFound,
    /// Every candidate, in document order.
    Ambiguous(Vec<usize>),
}

/// Looks up `chain` (as from [`parse`]) in `outline`.
pub(crate) fn find(outline: &Prepared, chain: &[&str]) -> Match {
    let wanted: Vec<String> = chain.iter().map(|piece| normalize(piece)).collect();
    let Some((last, ancestors)) = wanted.split_last() else {
        return Match::NotFound;
    };
    let candidates: Vec<usize> = (0..outline.texts.len())
        .filter(|&index| {
            outline.texts[index] == *last && {
                let mut wanted = ancestors.iter().peekable();
                for ancestor in outline.ancestors(index) {
                    if wanted.peek() == Some(&&outline.texts[ancestor]) {
                        wanted.next();
                    }
                }
                wanted.peek().is_none()
            }
        })
        .collect();
    match candidates.as_slice() {
        [] => Match::NotFound,
        [only] => Match::Found(*only),
        _ => {
            let exact: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&index| {
                    let full = outline.ancestors(index);
                    full.len() + 1 == wanted.len()
                        && full
                            .iter()
                            .chain(std::iter::once(&index))
                            .zip(&wanted)
                            .all(|(&heading, piece)| outline.texts[heading] == *piece)
                })
                .collect();
            match exact.as_slice() {
                [only] => Match::Found(*only),
                _ => Match::Ambiguous(candidates),
            }
        }
    }
}

/// Indices of the ancestors of `index`, outermost first.
fn ancestors_of(outline: &dyn Outline, index: usize) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut current = outline.heading(index).parent;
    while let Some(parent) = current {
        chain.push(parent);
        current = outline.heading(parent).parent;
    }
    chain.reverse();
    chain
}

/// The full chain of a heading: every ancestor's text, then its own, joined
/// by ` > ` (the form an author writes to disambiguate).
pub(crate) fn chain_label(outline: &dyn Outline, index: usize) -> String {
    let mut label = String::new();
    for heading in ancestors_of(outline, index)
        .into_iter()
        .chain(std::iter::once(index))
    {
        if !label.is_empty() {
            label.push_str(" > ");
        }
        label.push_str(outline.heading(heading).text);
    }
    label
}

/// The display label of a heading: `<number> <text>`; for an unnumbered
/// heading, the nearest numbered ancestor's `<number> <text>` followed by the
/// texts down to the heading, joined by ` > `; without a numbered ancestor,
/// the whole chain.
pub(crate) fn heading_label(outline: &dyn Outline, index: usize) -> String {
    let heading = outline.heading(index);
    if !heading.number.is_empty() {
        return format!("{} {}", heading.number, heading.text);
    }
    let ancestors = ancestors_of(outline, index);
    let start = ancestors
        .iter()
        .rposition(|&ancestor| !outline.heading(ancestor).number.is_empty());
    let mut label = String::new();
    let from = match start {
        Some(position) => {
            let numbered = outline.heading(ancestors[position]);
            label.push_str(numbered.number);
            label.push(' ');
            label.push_str(numbered.text);
            position + 1
        }
        None => 0,
    };
    for &ancestor in &ancestors[from..] {
        if !label.is_empty() {
            label.push_str(" > ");
        }
        label.push_str(outline.heading(ancestor).text);
    }
    if !label.is_empty() {
        label.push_str(" > ");
    }
    label.push_str(heading.text);
    label
}

/// Hand-built outlines for the tests of the test domain.
#[cfg(test)]
pub(crate) mod fixture {
    use std::collections::HashMap;

    use super::{DocLookup, Docs, HeadingRef, Outline};

    /// Headings as `(level, number, text)`; parents follow from the levels.
    #[derive(Debug, Clone)]
    pub(crate) struct TestOutline {
        pub title: String,
        pub headings: Vec<(u8, String, String, Option<usize>)>,
    }

    impl TestOutline {
        pub(crate) fn new(title: &str, headings: &[(u8, &str, &str)]) -> Self {
            let mut built: Vec<(u8, String, String, Option<usize>)> = Vec::new();
            for &(level, number, text) in headings {
                let parent = built.iter().rposition(|h| h.0 < level);
                built.push((level, number.to_owned(), text.to_owned(), parent));
            }
            Self {
                title: title.to_owned(),
                headings: built,
            }
        }
    }

    impl Outline for TestOutline {
        fn title(&self) -> &str {
            &self.title
        }
        fn count(&self) -> usize {
            self.headings.len()
        }
        fn heading(&self, index: usize) -> HeadingRef<'_> {
            let (level, number, text, parent) = &self.headings[index];
            HeadingRef {
                level: *level,
                number,
                text,
                parent: *parent,
            }
        }
    }

    /// Targets with an outline (`Ok`) or an unreadable one (`Err(reason)`).
    #[derive(Debug, Default)]
    pub(crate) struct TestDocs(pub HashMap<String, Result<TestOutline, String>>);

    impl TestDocs {
        pub(crate) fn with(mut self, target: &str, outline: TestOutline) -> Self {
            self.0.insert(target.to_owned(), Ok(outline));
            self
        }
        pub(crate) fn unreadable(mut self, target: &str, reason: &str) -> Self {
            self.0.insert(target.to_owned(), Err(reason.to_owned()));
            self
        }
    }

    impl Docs for TestDocs {
        fn lookup(&self, target: &str) -> DocLookup<'_> {
            match self.0.get(target) {
                None => DocLookup::Unknown,
                Some(Err(reason)) => DocLookup::Unreadable(reason.clone()),
                Some(Ok(outline)) => DocLookup::Ready(outline),
            }
        }
    }

    /// A small specification outline used across the tests.
    pub(crate) fn spec() -> TestOutline {
        TestOutline::new(
            "Sensor Gateway Specification",
            &[
                (2, "3.", "Boot"),                         // 0
                (3, "3.1.", "Power-on sequence"),          // 1
                (3, "3.2.", "Self test"),                  // 2
                (4, "", "Details"),                        // 3
                (5, "", "Timing"),                         // 4
                (2, "4.", "Recovery"),                     // 5
                (3, "4.1.", "Power-on sequence"),          // 6
                (3, "4.2.", "0x01 / 0x02 handling"),       // 7
                (2, "5.", "Limits"),                       // 8
                (3, "5.1.", "Limits"),                     // 9
                (3, "5.2.", "\u{FF08}Reserved\u{FF09} 1"), // 10 full-width brackets
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{TestOutline, spec};
    use super::*;

    fn lookup(text: &str) -> Match {
        let outline = spec();
        let reference = parse(text).unwrap();
        find(&Prepared::new(&outline), &reference.chain)
    }

    #[test]
    fn shape_errors() {
        assert_eq!(parse("spec Boot"), None, "missing #");
        assert_eq!(parse("#Boot"), None, "leading #");
        assert_eq!(parse("spec#"), None, "empty heading");
        assert_eq!(parse("spec#A >  > B"), None, "empty piece");
        assert_eq!(parse("  #Boot"), None, "blank target");
    }

    #[test]
    fn shape_splits_at_first_hash_and_on_separator() {
        let reference = parse(" spec # Boot > Self test#2 ").unwrap();
        assert_eq!(reference.target, "spec");
        assert_eq!(reference.chain, ["Boot", "Self test#2"]);
        let slash = parse("spec#0x01 / 0x02 handling").unwrap();
        assert_eq!(slash.chain, ["0x01 / 0x02 handling"]);
    }

    #[test]
    fn a_unique_heading_is_found_by_its_text_only() {
        assert_eq!(lookup("spec#Self test"), Match::Found(2));
        assert_eq!(lookup("spec#0x01 / 0x02 handling"), Match::Found(7));
        assert_eq!(lookup("spec#3.2. Self test"), Match::NotFound);
    }

    #[test]
    fn same_leaf_under_two_parents_is_ambiguous() {
        assert_eq!(
            lookup("spec#Power-on sequence"),
            Match::Ambiguous(vec![1, 6])
        );
    }

    #[test]
    fn an_ancestor_disambiguates() {
        assert_eq!(lookup("spec#Boot > Power-on sequence"), Match::Found(1));
        assert_eq!(lookup("spec#Recovery > Power-on sequence"), Match::Found(6));
    }

    #[test]
    fn ancestors_are_a_subsequence() {
        assert_eq!(lookup("spec#Boot > Timing"), Match::Found(4));
        assert_eq!(lookup("spec#Boot > Details > Timing"), Match::Found(4));
        assert_eq!(lookup("spec#Details > Boot > Timing"), Match::NotFound);
    }

    #[test]
    fn the_exact_full_chain_wins_over_its_parent() {
        // "Limits" is both 5. and its child 5.1.: the bare text is the
        // complete chain of 5. only, the doubled text that of 5.1.
        assert_eq!(lookup("spec#Limits"), Match::Found(8));
        assert_eq!(lookup("spec#Limits > Limits"), Match::Found(9));
    }

    #[test]
    fn same_text_twice_in_the_chain_needs_nesting() {
        assert_eq!(
            lookup("spec#Power-on sequence > Power-on sequence"),
            Match::NotFound
        );
    }

    #[test]
    fn comparison_uses_nfkc() {
        assert_eq!(lookup("spec#(Reserved) 1"), Match::Found(10));
        let outline = TestOutline::new("t", &[(2, "1.", "Mode 1")]);
        let prepared = Prepared::new(&outline);
        // Full-width digit one.
        assert_eq!(find(&prepared, &["Mode \u{FF11}"]), Match::Found(0));
        assert_eq!(find(&prepared, &["mode 1"]), Match::NotFound, "case kept");
    }

    #[test]
    fn labels() {
        let outline = spec();
        assert_eq!(heading_label(&outline, 1), "3.1. Power-on sequence");
        assert_eq!(
            heading_label(&outline, 4),
            "3.2. Self test > Details > Timing"
        );
        assert_eq!(chain_label(&outline, 6), "Recovery > Power-on sequence");
        let bare = TestOutline::new("t", &[(2, "", "Intro"), (3, "", "Scope")]);
        assert_eq!(heading_label(&bare, 1), "Intro > Scope");
    }
}
