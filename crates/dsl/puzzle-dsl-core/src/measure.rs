//! Text width estimation without loading fonts.
//!
//! Wireglyph and beautiful-mermaid estimate widths from per-character tables
//! that differ in content and in how the sum becomes pixels, so each renderer
//! keeps its own table and implements [`TextMeasurer`]. This module provides
//! the shared pieces: the trait and [`RunTable`], a run-length table over all
//! code points, as the goldens record them (`glyph-em-runs.json`,
//! `char-width-runs.json`).

use std::borrow::Cow;

/// A width estimator. Implemented by each renderer crate for its own table.
pub trait TextMeasurer {
    /// The table value of one character: em for Wireglyph, a width class
    /// ratio for beautiful-mermaid.
    fn advance(&self, c: char) -> f64;

    /// The width in pixels of `text` at `font_size` and CSS `weight`.
    /// Implementations sum `advance` from left to right, as the TypeScript does,
    /// so that results are bit-identical to the goldens.
    fn width(&self, text: &str, font_size: f64, weight: u16) -> f64;

    /// `sum(advance(c))` over the characters of `text`, left to right.
    fn total_advance(&self, text: &str) -> f64 {
        text.chars().fold(0.0, |sum, c| sum + self.advance(c))
    }
}

/// Inclusive range of code points sharing one value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub first: u32,
    pub last: u32,
    pub value: f64,
}

/// Why a run list is not a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunTableError {
    /// A run has `first > last` or reaches past U+10FFFF.
    BadRange { index: usize },
    /// A run starts at or before the end of the previous one.
    Unordered { index: usize },
}

impl std::fmt::Display for RunTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunTableError::BadRange { index } => write!(f, "run {index} has an invalid range"),
            RunTableError::Unordered { index } => {
                write!(f, "run {index} overlaps or precedes the previous run")
            }
        }
    }
}

impl std::error::Error for RunTableError {}

const MAX_CODE_POINT: u32 = 0x0010_FFFF;

fn lookup(runs: &[Run], c: char) -> Option<f64> {
    let cp = u32::from(c);
    let index = runs.partition_point(|run| run.last < cp);
    runs.get(index)
        .filter(|run| run.first <= cp)
        .map(|run| run.value)
}

/// Sorted, non-overlapping runs. Lookup is a binary search.
#[derive(Debug, Clone, PartialEq)]
pub struct RunTable {
    runs: Cow<'static, [Run]>,
}

impl RunTable {
    /// A table over a static run list (a generated array). The list is not
    /// validated; use [`RunTable::new`] when it comes from data.
    pub const fn from_static(runs: &'static [Run]) -> Self {
        Self {
            runs: Cow::Borrowed(runs),
        }
    }

    /// Validates `runs`: ascending, non-overlapping, within `U+0000..=U+10FFFF`.
    pub fn new(runs: Vec<Run>) -> Result<Self, RunTableError> {
        let mut previous_last: Option<u32> = None;
        for (index, run) in runs.iter().enumerate() {
            if run.first > run.last || run.last > MAX_CODE_POINT {
                return Err(RunTableError::BadRange { index });
            }
            if previous_last.is_some_and(|last| run.first <= last) {
                return Err(RunTableError::Unordered { index });
            }
            previous_last = Some(run.last);
        }
        Ok(Self {
            runs: Cow::Owned(runs),
        })
    }

    /// Compresses `value` over every scalar value. Surrogates (which no `char`
    /// can be) are folded into the neighbouring run, as the goldens measure
    /// them as themselves: they are never looked up.
    pub fn from_fn(mut value: impl FnMut(char) -> f64) -> Self {
        let mut runs: Vec<Run> = Vec::new();
        let mut cp = 0u32;
        while cp <= MAX_CODE_POINT {
            let Some(c) = char::from_u32(cp) else {
                if let Some(run) = runs.last_mut() {
                    run.last = cp;
                }
                cp += 1;
                continue;
            };
            let v = value(c);
            match runs.last_mut() {
                // Equal bits, not `==`: keeps NaN runs together and 0.0 apart from -0.0.
                Some(run) if run.value.to_bits() == v.to_bits() => run.last = cp,
                _ => runs.push(Run {
                    first: cp,
                    last: cp,
                    value: v,
                }),
            }
            cp += 1;
        }
        Self {
            runs: Cow::Owned(runs),
        }
    }

    /// The value of `c`, or `None` if no run covers it.
    pub fn get(&self, c: char) -> Option<f64> {
        lookup(&self.runs, c)
    }

    /// The value of `c`, or `fallback` where no run covers it.
    pub fn get_or(&self, c: char, fallback: f64) -> f64 {
        self.get(c).unwrap_or(fallback)
    }

    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The first scalar value where this table disagrees with `expected`
    /// (the runs of a golden, `[first, last, value]` triples), with both
    /// values; `None` if they agree everywhere outside the surrogates.
    pub fn first_mismatch(&self, expected: &[Run]) -> Option<(char, Option<f64>, Option<f64>)> {
        let mut boundaries: Vec<u32> = vec![0];
        for run in self.runs.iter().chain(expected.iter()) {
            boundaries.push(run.first);
            boundaries.push(run.last.saturating_add(1));
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        // Within a stretch between two boundaries both tables are constant.
        for cp in boundaries.into_iter().filter(|cp| *cp <= MAX_CODE_POINT) {
            // A stretch that starts inside the surrogates continues at U+E000.
            let cp = if (0xD800..=0xDFFF).contains(&cp) {
                0xE000
            } else {
                cp
            };
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let (a, b) = (self.get(c), lookup(expected, c));
            let same = match (a, b) {
                (Some(a), Some(b)) => a.to_bits() == b.to_bits() || a == b,
                (None, None) => true,
                _ => false,
            };
            if !same {
                return Some((c, a, b));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> RunTable {
        RunTable::new(vec![
            Run {
                first: 0,
                last: 31,
                value: 0.72,
            },
            Run {
                first: 32,
                last: 32,
                value: 0.3,
            },
            Run {
                first: 33,
                last: 0x0010_FFFF,
                value: 1.0,
            },
        ])
        .unwrap()
    }

    #[test]
    fn lookup_finds_the_covering_run() {
        let t = table();
        assert_eq!(t.get('\u{0}'), Some(0.72));
        assert_eq!(t.get('\u{1f}'), Some(0.72));
        assert_eq!(t.get(' '), Some(0.3));
        assert_eq!(t.get('!'), Some(1.0));
        assert_eq!(t.get('日'), Some(1.0));
        assert_eq!(t.get('\u{10FFFF}'), Some(1.0));
    }

    #[test]
    fn gaps_are_none_and_get_or_falls_back() {
        let t = RunTable::new(vec![Run {
            first: 65,
            last: 90,
            value: 1.2,
        }])
        .unwrap();
        assert_eq!(t.get('a'), None);
        assert_eq!(t.get('@'), None);
        assert_eq!(t.get_or('a', 9.0), 9.0);
        assert_eq!(t.get_or('M', 9.0), 1.2);
    }

    #[test]
    fn invalid_run_lists_are_rejected() {
        let run = |first, last| Run {
            first,
            last,
            value: 0.0,
        };
        assert_eq!(
            RunTable::new(vec![run(5, 4)]),
            Err(RunTableError::BadRange { index: 0 })
        );
        assert_eq!(
            RunTable::new(vec![run(0, 0x0011_0000)]),
            Err(RunTableError::BadRange { index: 0 })
        );
        assert_eq!(
            RunTable::new(vec![run(0, 10), run(10, 20)]),
            Err(RunTableError::Unordered { index: 1 })
        );
        assert_eq!(
            RunTable::new(vec![run(10, 20), run(0, 5)]),
            Err(RunTableError::Unordered { index: 1 })
        );
    }

    #[test]
    fn from_fn_compresses_and_round_trips() {
        let f = |c: char| match c {
            ' ' => 0.3,
            'a'..='z' => 1.0,
            '\u{3040}'..='\u{30ff}' => 2.0,
            _ => 0.5,
        };
        let t = RunTable::from_fn(f);
        assert!(t.runs().len() < 12, "{} runs", t.runs().len());
        assert_eq!(t.runs().first().map(|r| r.first), Some(0));
        assert_eq!(t.runs().last().map(|r| r.last), Some(0x0010_FFFF));
        for c in [
            '\0',
            ' ',
            'a',
            'z',
            'A',
            'あ',
            'ヿ',
            '日',
            '\u{10FFFF}',
            '\u{d7ff}',
            '\u{e000}',
        ] {
            assert_eq!(t.get(c), Some(f(c)), "{c:?}");
        }
        assert_eq!(t.first_mismatch(t.runs()), None);
    }

    #[test]
    fn first_mismatch_reports_the_character() {
        let a = table();
        let b = RunTable::new(vec![
            Run {
                first: 0,
                last: 31,
                value: 0.72,
            },
            Run {
                first: 32,
                last: 32,
                value: 0.3,
            },
            Run {
                first: 33,
                last: 0x3000,
                value: 1.0,
            },
            Run {
                first: 0x3001,
                last: 0x0010_FFFF,
                value: 2.0,
            },
        ])
        .unwrap();
        assert_eq!(
            a.first_mismatch(b.runs()),
            Some(('\u{3001}', Some(1.0), Some(2.0)))
        );
        let partial = [Run {
            first: 0,
            last: 31,
            value: 0.72,
        }];
        assert_eq!(a.first_mismatch(&partial), Some((' ', Some(0.3), None)));
    }

    struct Em;
    impl TextMeasurer for Em {
        fn advance(&self, c: char) -> f64 {
            if c == ' ' { 0.5 } else { 1.0 }
        }
        fn width(&self, text: &str, font_size: f64, _weight: u16) -> f64 {
            self.total_advance(text) * font_size
        }
    }

    #[test]
    fn total_advance_sums_characters_not_bytes() {
        let m = Em;
        assert_eq!(m.total_advance("a b"), 2.5);
        assert_eq!(m.total_advance("日本"), 2.0);
        assert_eq!(m.width("a b", 10.0, 400), 25.0);
        assert_eq!(m.total_advance(""), 0.0);
    }
}
