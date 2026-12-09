//! Kani proof harnesses for section numbering. See `docs/design/puzzle/verification.md`.

use crate::numbering::{LEVELS, advance};

/// `advance` adds one to the counter of the heading's level, restarts the deeper counters
/// and leaves the shallower ones, for every state in which the addition cannot overflow.
#[kani::proof]
#[kani::unwind(7)]
fn advance_counts_the_level_and_restarts_the_deeper_ones() {
    let before: [u32; LEVELS] = kani::any();
    let level: usize = kani::any();
    kani::assume((2..=6).contains(&level));
    kani::assume(before[level - 2] < u32::MAX);
    let mut after = before;
    advance(&mut after, level);
    for (i, (&old, &new)) in before.iter().zip(&after).enumerate() {
        if i + 2 < level {
            assert!(new == old);
        } else if i + 2 == level {
            assert!(new == old + 1);
        } else {
            assert!(new == 0);
        }
    }
}

/// Whether the number `a` comes before `b` in document order: the first part where they differ
/// is smaller in `a`, or `a` is a proper prefix of `b`.
fn before(a: &[u32], b: &[u32]) -> bool {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
        i += 1;
    }
    a.len() < b.len()
}

/// Whatever the order and depth of up to four headings, each number (the counters up to its
/// level) comes after the one before it in document order, and no number has a zero at its
/// own level: siblings count up by one and a deeper level restarts under a new parent.
#[kani::proof]
#[kani::unwind(8)]
fn numbers_strictly_increase_in_document_order() {
    let mut counters = [0u32; LEVELS];
    let mut previous = [0u32; LEVELS];
    let mut previous_len = 0;
    for _ in 0..4 {
        let level: usize = kani::any();
        kani::assume((2..=6).contains(&level));
        advance(&mut counters, level);
        let number = &counters[..level - 1];
        assert!(number[level - 2] >= 1);
        assert!(before(&previous[..previous_len], number));
        if previous_len >= number.len() {
            // The next sibling: the same parents, one more at its own level.
            for i in 0..level - 2 {
                assert!(number[i] == previous[i]);
            }
            assert!(number[level - 2] == previous[level - 2] + 1);
        }
        previous = [0; LEVELS];
        for (i, &part) in number.iter().enumerate() {
            previous[i] = part;
        }
        previous_len = number.len();
    }
}
