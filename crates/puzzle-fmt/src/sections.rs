//! Section numbers on H2-H6 headings, and on the H1s after the title.

use std::fmt;

use crate::edit::Edit;
use crate::number::section_number_len;
use crate::numbering::{Action, LEVELS, action, advance};
use crate::scan::{Block, Scan};
use crate::{NumberMode, NumberStyle};

/// Where numbering stands in a document: how many H2-H6 headings have been
/// numbered so far, at each level, and whether the document title has been
/// passed. It is what a heading's number is read from, and what numbering a
/// document in several files carries from one file into the next.
///
/// The build takes the first H1 of the assembled document as its title and
/// every later H1 as a chapter, counted and numbered as an H2 is. The title
/// flag is how a later file knows which it is looking at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SectionCounters {
    pub(crate) levels: [u32; LEVELS],
    title: bool,
}

impl SectionCounters {
    /// Whether the document title (its first H1) has been passed.
    #[must_use]
    pub fn title_passed(&self) -> bool {
        self.title
    }
}

/// Section numbers went past what a counter holds (`u32::MAX`). It takes a
/// document with billions of chapters, which a book of included files reaches
/// only by including files that include files many times over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CounterOverflow;

impl fmt::Display for CounterOverflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("there are more sections than a section number can count")
    }
}

impl std::error::Error for CounterOverflow {}

/// What numbering a file does to [`SectionCounters`], as a function of the
/// counters it starts from. Numbering never lowers a counter, and a heading of a
/// level resets the deeper ones, so what a file does is: counters above the
/// shallowest level it counts stay, that level goes up by a fixed amount, and
/// the deeper levels end at fixed values. Including a file again advances the
/// counters by its effect, without numbering it again.
///
/// Whether the file fits the counters it starts from is a different matter:
/// a deeper level may count up before a shallower heading resets it (`###`
/// then `##`), so the effect also holds how far each level goes up before its
/// first reset, which is what has to fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionEffect {
    /// The shallowest level the file advanced, or `LEVELS` when it advanced none.
    from: usize,
    /// For each level, how many times the file counted it before a shallower
    /// heading reset it. Zero above `from`; the level `from` is never reset, so
    /// it holds the whole increase.
    pre: [u32; LEVELS],
    /// The counters the file left, of which the levels below `from` are used.
    left: [u32; LEVELS],
    title: bool,
}

impl SectionEffect {
    /// The effect of a file that leaves `counters` as they are.
    #[must_use]
    pub fn unchanged(counters: &SectionCounters) -> Self {
        Trace::default().effect(counters)
    }

    /// Takes `counters` to where the file leaves them. `counters` must be in
    /// the title state the file was numbered from; its levels may be anything.
    /// When a counter would overflow, as numbering the file from `counters`
    /// would, `counters` is left as it was.
    ///
    /// # Errors
    ///
    /// [`CounterOverflow`] when a counter the file advances does not fit a `u32`.
    pub fn apply(&self, counters: &mut SectionCounters) -> Result<(), CounterOverflow> {
        let fits = counters
            .levels
            .iter()
            .zip(&self.pre)
            .all(|(&level, &more)| level.checked_add(more).is_some());
        if !fits {
            return Err(CounterOverflow);
        }
        if self.from < LEVELS {
            counters.levels[self.from] += self.pre[self.from];
            counters.levels[self.from + 1..].copy_from_slice(&self.left[self.from + 1..]);
        }
        counters.title = self.title;
        Ok(())
    }
}

/// What a file has done to the counters so far, in the terms of
/// [`SectionEffect`].
#[derive(Debug, Clone, Copy)]
struct Trace {
    from: usize,
    pre: [u32; LEVELS],
}

impl Default for Trace {
    fn default() -> Self {
        Self {
            from: LEVELS,
            pre: [0; LEVELS],
        }
    }
}

impl Trace {
    /// Follows what happened to the counters across one heading.
    fn counted(&mut self, before: &[u32; LEVELS], after: &[u32; LEVELS]) {
        if let Some(level) = (0..LEVELS).find(|&i| before[i] != after[i]) {
            let mut pre = [0; LEVELS];
            pre[level] = 1;
            self.then(level, &pre);
        }
    }

    /// Follows what an included file did: it starts from the counters as
    /// they stand, so it adds to the levels that nothing here has reset.
    fn then(&mut self, from: usize, pre: &[u32; LEVELS]) {
        for (level, (mine, &more)) in self.pre.iter_mut().zip(pre).enumerate() {
            if level <= self.from {
                *mine = mine.saturating_add(more);
            }
        }
        self.from = self.from.min(from);
    }

    fn effect(self, exit: &SectionCounters) -> SectionEffect {
        SectionEffect {
            from: self.from,
            pre: self.pre,
            left: exit.levels,
            title: exit.title,
        }
    }
}

/// One stop of numbering: a heading to number, or an include to number first.
#[derive(Debug, Clone, Copy)]
enum Item {
    Heading {
        start: usize,
        end: usize,
        level: usize,
        /// The heading starts its line, so its text can be rewritten.
        rewritable: bool,
    },
    Include(usize),
}

/// Numbering of one text, which stops at each of its includes so that the
/// caller can number the included text first, on its own stack.
#[derive(Debug)]
pub(crate) struct Pass {
    items: Vec<Item>,
    next: usize,
    mode: NumberMode,
    depth: u8,
    style: NumberStyle,
    edits: Vec<Edit>,
    trace: Trace,
}

impl Pass {
    /// Numbering of the root-level ATX headings of `text`. `includes` holds the
    /// 1-based lines of its `[include]` lines, in increasing order; an include
    /// is reached before the first heading below its line, or at the end.
    ///
    /// A text that cannot be read numbers nothing, but its includes still count.
    pub(crate) fn new(
        text: &str,
        mode: NumberMode,
        depth: u8,
        style: NumberStyle,
        includes: &[usize],
    ) -> Self {
        let Some(scan) = Scan::new(text) else {
            let items = if mode == NumberMode::Keep {
                Vec::new()
            } else {
                (0..includes.len()).map(Item::Include).collect()
            };
            return Self::with_items(items, mode, depth, style);
        };
        Self::from_scan(&scan, mode, depth, style, includes)
    }

    pub(crate) fn from_scan(
        scan: &Scan,
        mode: NumberMode,
        depth: u8,
        style: NumberStyle,
        includes: &[usize],
    ) -> Self {
        let mut items = Vec::new();
        if mode != NumberMode::Keep {
            let mut next = 0;
            for block in scan.root_blocks() {
                let Block::Heading(heading) = block else {
                    continue;
                };
                let Some(pos) = &heading.position else {
                    continue;
                };
                while includes.get(next).is_some_and(|&l| l < pos.start.line) {
                    items.push(Item::Include(next));
                    next += 1;
                }
                let (start, end) = scan.line_range(pos.start.line);
                let rewritable = pos.start.offset == start;
                let level = usize::from(heading.depth);
                // An H1 is counted wherever it stands; the other levels only
                // when they start their line.
                if rewritable || level == 1 {
                    items.push(Item::Heading {
                        start,
                        end,
                        level,
                        rewritable,
                    });
                }
            }
            items.extend((next..includes.len()).map(Item::Include));
        }
        Self::with_items(items, mode, depth, style)
    }

    fn with_items(items: Vec<Item>, mode: NumberMode, depth: u8, style: NumberStyle) -> Self {
        Self {
            items,
            next: 0,
            mode,
            depth,
            style,
            edits: Vec::new(),
            trace: Trace::default(),
        }
    }

    /// Numbers the headings of `text` (the text the pass was made from) up to
    /// the next include and returns its index, or `None` when the text is done.
    /// `counters` must carry what the included text numbered when this is
    /// called again.
    ///
    /// # Errors
    ///
    /// [`CounterOverflow`] when a heading's counter would pass `u32::MAX`.
    pub(crate) fn advance(
        &mut self,
        text: &str,
        counters: &mut SectionCounters,
    ) -> Result<Option<usize>, CounterOverflow> {
        while let Some(&item) = self.items.get(self.next) {
            self.next += 1;
            match item {
                Item::Include(i) => return Ok(Some(i)),
                Item::Heading {
                    start,
                    end,
                    level,
                    rewritable,
                } => {
                    let line = &text[start..end];
                    let before = counters.levels;
                    let new = if level == 1 {
                        self.h1(line, rewritable, counters)?
                    } else {
                        self.room(level, counters)?;
                        rewrite(
                            line,
                            level,
                            self.mode,
                            self.depth,
                            self.style,
                            &mut counters.levels,
                        )
                    };
                    self.trace.counted(&before, &counters.levels);
                    if let Some(new) = new {
                        self.edits.push(Edit::replace(start, end, new));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Notes that the file of the include `advance` stopped at has been
    /// numbered, with `effect` as what it did to the counters. The effect of
    /// this text, from [`effect`](Self::effect), includes it.
    pub(crate) fn included(&mut self, effect: &SectionEffect) {
        self.trace.then(effect.from, &effect.pre);
    }

    /// What numbering this text did, once `advance` has returned `None`:
    /// `exit` are the counters it left.
    pub(crate) fn effect(&self, exit: &SectionCounters) -> SectionEffect {
        self.trace.effect(exit)
    }

    /// Whether a heading of `level` (2-6) can be counted. `rewrite` and
    /// `numbering::advance` add to the counter without checking, so this is
    /// checked first. A heading that is not going to be numbered (an H2 under
    /// `=====`) is refused too when its counter is already full, which no real
    /// document reaches.
    fn room(&self, level: usize, counters: &SectionCounters) -> Result<(), CounterOverflow> {
        let counted = matches!(action(self.mode, self.depth, level), Action::Number);
        if counted && counters.levels[level - 2] == u32::MAX {
            Err(CounterOverflow)
        } else {
            Ok(())
        }
    }

    /// The new text of the H1 `line`, or `None` when it stays as written. The
    /// first H1 of the document is its title and is left alone. Every later one
    /// is a chapter, which the build counts and strips numbers from as it does an
    /// H2: it is numbered as an H2 (`# 3. Title`), and advances the counters
    /// even when its text cannot be rewritten (`Title` over `=====`, an empty
    /// heading).
    fn h1(
        &self,
        line: &str,
        rewritable: bool,
        counters: &mut SectionCounters,
    ) -> Result<Option<String>, CounterOverflow> {
        if !counters.title {
            counters.title = true;
            return Ok(None);
        }
        self.room(2, counters)?;
        let before = counters.levels;
        // `rewrite` knows H2-H6; the extra `#` makes the H1 an H2 for it.
        let new = rewritable
            .then(|| format!("#{line}"))
            .and_then(|h2| {
                rewrite(
                    &h2,
                    2,
                    self.mode,
                    self.depth,
                    self.style,
                    &mut counters.levels,
                )
            })
            .map(|h2| h2[1..].to_owned());
        if counters.levels == before && matches!(action(self.mode, self.depth, 2), Action::Number) {
            advance(&mut counters.levels, 2);
        }
        Ok(new)
    }

    pub(crate) fn into_edits(self) -> Vec<Edit> {
        self.edits
    }
}

/// The new text of the heading `line` of `level`, or `None` when it stays as
/// written. A numbered heading advances `counters`.
///
/// `verification/lean` models this function (`Puzzle.Headings.rewrite`) and
/// checks the model against it in `model_check`.
pub(crate) fn rewrite(
    line: &str,
    level: usize,
    mode: NumberMode,
    depth: u8,
    style: NumberStyle,
    counters: &mut [u32; LEVELS],
) -> Option<String> {
    if !(2..=6).contains(&level) {
        return None;
    }
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    let blanks = line[hashes..]
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if hashes != level || blanks == 0 {
        return None;
    }
    let head = &line[..hashes + blanks];
    let rest = &line[hashes + blanks..];
    let act = action(mode, depth, level);
    if let Action::Keep = act {
        return None;
    }

    let (text, anchor) = split_anchor(rest);
    let text = strip_numbers(text, level - 1, style == NumberStyle::Dotted);
    let new = if let Action::Number = act {
        advance(counters, level);
        let number = number_text(&counters[..level - 1], style);
        if text.is_empty() {
            format!("{head}{number}{anchor}")
        } else {
            format!("{head}{number} {text}{anchor}")
        }
    } else if text.is_empty() {
        format!("{head}{}", anchor.trim_start())
    } else {
        format!("{head}{text}{anchor}")
    };
    let new = new.trim_end();
    (new != line).then(|| new.to_owned())
}

/// `text` without its leading section numbers, each of `parts` parts in the
/// style (see [`section_number_len`]). All of them go, so that a doubled number
/// (`1. 1. 概要`) is repaired and stripping twice strips nothing more.
fn strip_numbers(mut text: &str, parts: usize, dotted: bool) -> &str {
    while let Some(len) = section_number_len(text, parts, dotted) {
        text = &text[len..];
    }
    text
}

fn number_text(counters: &[u32], style: NumberStyle) -> String {
    let mut text = counters
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    if style == NumberStyle::Dotted {
        text.push('.');
    }
    text
}

/// Splits a trailing `{#id}` anchor (with the blanks around it) from the text.
fn split_anchor(rest: &str) -> (&str, &str) {
    let trimmed = rest.trim_end();
    if let Some(open) = trimmed.rfind("{#").filter(|_| trimmed.ends_with('}')) {
        let id = &trimmed[open + 2..trimmed.len() - 1];
        if !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            let text_end = trimmed[..open].trim_end().len();
            return (&rest[..text_end], &rest[text_end..]);
        }
    }
    (rest, "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::apply;

    /// Counters in a document whose title is passed, with `first` H2 sections
    /// counted.
    fn after(first: u32) -> SectionCounters {
        let mut counters = SectionCounters::default();
        counters.levels[0] = first;
        counters.title = true;
        counters
    }

    fn run(
        text: &str,
        mode: NumberMode,
        counters: &mut SectionCounters,
    ) -> Result<String, CounterOverflow> {
        let mut pass = Pass::new(text, mode, 4, NumberStyle::Dotted, &[]);
        pass.advance(text, counters)?;
        Ok(apply(text, pass.into_edits()))
    }

    /// Numbers `parent` from `entry`, with `child` as the file its one include
    /// (at the line in `includes`, if any) names. Returns the counters it
    /// leaves and its effect, which includes the child's.
    fn walk(
        parent: &str,
        includes: &[usize],
        child: &str,
        entry: SectionCounters,
    ) -> Result<(SectionCounters, SectionEffect), CounterOverflow> {
        let mut counters = entry;
        let mut pass = Pass::new(parent, NumberMode::Add, 4, NumberStyle::Dotted, includes);
        while pass.advance(parent, &mut counters)?.is_some() {
            let mut inner = Pass::new(child, NumberMode::Add, 4, NumberStyle::Dotted, &[]);
            inner.advance(child, &mut counters)?;
            pass.included(&inner.effect(&counters));
        }
        let effect = pass.effect(&counters);
        Ok((counters, effect))
    }

    fn effect_of(text: &str, entry: SectionCounters) -> SectionEffect {
        walk(text, &[], "", entry).unwrap().1
    }

    #[test]
    fn an_effect_that_overflows_leaves_the_counters_as_they_were() {
        let effect = effect_of("## a\n\n## b\n\n### c\n", after(0));

        let mut near = after(u32::MAX - 1);
        assert_eq!(effect.apply(&mut near), Err(CounterOverflow));
        assert_eq!(near, after(u32::MAX - 1));

        let mut fits = after(u32::MAX - 2);
        assert_eq!(effect.apply(&mut fits), Ok(()));
        assert_eq!(fits.levels[0], u32::MAX);
        assert_eq!(fits.levels[1], 1);
    }

    #[test]
    fn an_effect_checks_a_level_that_a_shallower_heading_resets() {
        // The H3 counts the second level before the H2 resets it.
        let effect = effect_of("### a\n\n## b\n", after(0));
        let mut full = after(0);
        full.levels[1] = u32::MAX;
        let before = full;
        assert_eq!(effect.apply(&mut full), Err(CounterOverflow));
        assert_eq!(full, before);
        assert_eq!(
            walk("### a\n\n## b\n", &[], "", before).map(|(c, _)| c),
            Err(CounterOverflow)
        );

        // A level that the file counts only after a reset is not checked.
        let effect = effect_of("## a\n\n### b\n", after(0));
        let mut full = after(0);
        full.levels[1] = u32::MAX;
        assert_eq!(effect.apply(&mut full), Ok(()));
        assert_eq!(full.levels[..2], [1, 1]);
    }

    #[test]
    fn an_effect_checks_what_an_included_file_counts_before_it_resets() {
        // The include counts the third level, then the parent resets it.
        let parent = "## a\n\n[include](c.md)\n\n## b\n";
        let (_, effect) = walk(parent, &[3], "#### x\n\n### y\n", after(0)).unwrap();
        let mut full = after(0);
        full.levels[2] = u32::MAX;
        // The H2 `a` resets the third level before the include counts it.
        assert_eq!(effect.apply(&mut full), Ok(()));

        let parent = "[include](c.md)\n\n## b\n";
        let (_, effect) = walk(parent, &[1], "#### x\n\n### y\n", after(0)).unwrap();
        let mut full = after(0);
        full.levels[2] = u32::MAX;
        assert_eq!(effect.apply(&mut full), Err(CounterOverflow));
    }

    /// A small deterministic generator, so that a failure can be repeated.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            u32::try_from((self.0 >> 20) % u64::from(n)).unwrap()
        }

        fn headings(&mut self, count: u32) -> String {
            let mut text = String::new();
            for _ in 0..count {
                text.push_str(&"#".repeat(1 + self.below(6) as usize));
                text.push_str(" h\n\n");
            }
            text
        }

        fn counters(&mut self, values: &[u32]) -> SectionCounters {
            let mut counters = after(0);
            for level in &mut counters.levels {
                *level = values[self.below(u32::try_from(values.len()).unwrap()) as usize];
            }
            counters
        }
    }

    #[test]
    fn applying_an_effect_agrees_with_numbering_again() {
        let near = [0, 1, 2, u32::MAX - 2, u32::MAX - 1, u32::MAX];
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut failed, mut passed) = (0, 0);
        // Miri runs each case thousands of times slower; a few cases still check for undefined behaviour.
        let cases = if cfg!(miri) { 40 } else { 4000 };
        for _ in 0..cases {
            // Headings of any level (H1 is a chapter, H6 is not numbered),
            // with an include of a file with headings of its own in the middle.
            let before = rng.below(5);
            let after_include = rng.below(5);
            let with_include = rng.below(3) != 0;
            let child_headings = rng.below(5);
            let child = rng.headings(child_headings);
            let mut parent = rng.headings(before);
            let mut includes = Vec::new();
            if with_include {
                includes.push(usize::try_from(2 * before + 1).unwrap());
                parent.push_str("[include](c.md)\n\n");
            }
            parent.push_str(&rng.headings(after_include));

            // The effect is taken where the counters are small, as it is
            // when a file is first numbered, and used where they are not.
            let base = rng.counters(&[0, 1, 2]);
            let (_, effect) = walk(&parent, &includes, &child, base).unwrap();
            let entry = rng.counters(&near);

            let fresh = walk(&parent, &includes, &child, entry).map(|(c, _)| c);
            let mut applied = entry;
            let cached = effect.apply(&mut applied).map(|()| applied);
            assert_eq!(
                cached, fresh,
                "{parent:?} with {child:?} from {entry:?} (effect taken from {base:?})"
            );
            if cached.is_err() {
                assert_eq!(applied, entry);
                failed += 1;
            } else {
                passed += 1;
            }
        }
        // Both outcomes are common among the cases.
        assert!(
            failed > cases / 20 && passed > cases / 20,
            "{failed} failed, {passed} passed"
        );
    }

    #[test]
    fn a_heading_that_would_pass_the_last_number_fails() {
        let mut counters = after(u32::MAX - 1);
        assert_eq!(
            run("## A\n", NumberMode::Add, &mut counters).as_deref(),
            Ok("## 4294967295. A\n")
        );
        assert_eq!(
            run("## B\n", NumberMode::Add, &mut counters),
            Err(CounterOverflow)
        );
        assert_eq!(counters, after(u32::MAX));
    }

    #[test]
    fn a_chapter_h1_that_would_pass_the_last_number_fails() {
        // Rewritten or not, a chapter H1 is counted as an H2.
        for text in ["# Part\n", "Part\n====\n"] {
            assert_eq!(
                run(text, NumberMode::Add, &mut after(u32::MAX)),
                Err(CounterOverflow),
                "{text:?}"
            );
        }
        // The title is not counted.
        let mut counters = after(u32::MAX);
        counters.title = false;
        assert_eq!(
            run("# Title\n", NumberMode::Add, &mut counters).as_deref(),
            Ok("# Title\n")
        );
    }

    #[test]
    fn only_counted_headings_can_overflow() {
        let mut counters = after(u32::MAX);
        // A deeper level restarts below the full one.
        assert_eq!(
            run("### Sub\n", NumberMode::Add, &mut counters).as_deref(),
            Ok("### 4294967295.1. Sub\n")
        );
        // Removing and keeping count nothing.
        for mode in [NumberMode::Remove, NumberMode::Keep] {
            assert!(run("## A\n\n# B\n", mode, &mut after(u32::MAX)).is_ok());
        }
    }
}
