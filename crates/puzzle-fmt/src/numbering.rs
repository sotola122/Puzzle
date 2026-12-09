//! Section-number arithmetic, kept free of text so that Charon and Aeneas
//! translate it to Lean, where `verification/lean` proves it correct.
//!
//! Keep to what Aeneas supports: fixed-size arrays, `while` loops, integer
//! arithmetic and plain enums. Regenerate the Lean translation with
//! `verification/lean/extract.sh` after changing this file.

use crate::NumberMode;

/// Number of counted levels: H2 to H6.
pub(crate) const LEVELS: usize = 5;

/// What `format` does with the number of one H2-H6 heading.
pub(crate) enum Action {
    /// Leave the heading as written. It is not counted.
    Keep,
    /// Remove its number. It is not counted.
    Strip,
    /// Count it and write its number.
    Number,
}

/// The action for a heading of `level` (2-6). `depth` counts the numbered
/// levels from H2 and is clamped to 1-5.
pub(crate) fn action(mode: NumberMode, depth: u8, level: usize) -> Action {
    let within = level <= usize::from(depth.clamp(1, 5)) + 1;
    match mode {
        NumberMode::Keep => Action::Keep,
        NumberMode::Remove => Action::Strip,
        NumberMode::Add => {
            if within {
                Action::Number
            } else {
                Action::Keep
            }
        }
        NumberMode::Update => {
            if within {
                Action::Number
            } else {
                Action::Strip
            }
        }
    }
}

/// Counts a heading of `level` (2-6): the counter of its level goes up by one
/// and the deeper counters restart at 0. Its number is `counters[..level - 1]`.
pub(crate) fn advance(counters: &mut [u32; LEVELS], level: usize) {
    let i = level - 2;
    counters[i] += 1;
    let mut j = i + 1;
    while j < LEVELS {
        counters[j] = 0;
        j += 1;
    }
}
