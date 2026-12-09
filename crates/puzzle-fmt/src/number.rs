//! Number prefixes such as `1.`, `1.2` and `2.3.1.` at the start of a text.

/// Length of the number prefix of `s`, with the blanks that follow it.
///
/// The prefix is dot-separated runs of ASCII digits with an optional final dot
/// and must be followed by a blank (not a line break) or by the end of `s`.
/// `min_parts` is the least number of digit runs. Returns `None` otherwise.
pub(crate) fn prefix_len(s: &str, min_parts: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut parts = 0;
    loop {
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        parts += 1;
        if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
    }
    if parts < min_parts {
        return None;
    }
    with_blanks(s, i)
}

/// Length of the section number of `parts` parts at the start of `s`, with the
/// blanks that follow it: `1.2.` when `dotted`, `1.2` otherwise.
///
/// The number must be followed by a blank, a line break or the end of `s`, so
/// `1.2` is not a one-part number and `3.4 GHz` is not a three-part one.
/// `verification/lean` models this function (`Puzzle.Headings.afterNumber`).
pub(crate) fn section_number_len(s: &str, parts: usize, dotted: bool) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    for part in 0..parts {
        if part > 0 {
            if b.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    if dotted {
        if b.get(i) != Some(&b'.') {
            return None;
        }
        i += 1;
    }
    with_blanks(s, i)
}

/// `i` and the blanks (not line breaks) after it, when there is at least one
/// blank or `i` is at a line break or at the end of `s`.
fn with_blanks(s: &str, i: usize) -> Option<usize> {
    let blanks: usize = s[i..]
        .chars()
        .take_while(|c| !matches!(c, '\n' | '\r') && c.is_whitespace())
        .map(char::len_utf8)
        .sum();
    let at_end = i + blanks == s.len() || matches!(s.as_bytes()[i + blanks], b'\n' | b'\r');
    (blanks > 0 || at_end).then_some(i + blanks)
}

#[cfg(test)]
mod tests {
    use super::{prefix_len, section_number_len};

    #[test]
    fn recognises_numbers_followed_by_a_blank_or_the_end() {
        assert_eq!(prefix_len("1. Intro", 1), Some(3));
        assert_eq!(prefix_len("1.2.3 text", 1), Some(6));
        assert_eq!(prefix_len("1.2.3.　全角", 1), Some("1.2.3.　".len()));
        assert_eq!(prefix_len("2.", 1), Some(2));
        assert_eq!(prefix_len("7", 1), Some(1));
        assert_eq!(prefix_len("1.1\nnext", 2), Some(3));
    }

    #[test]
    fn rejects_numbers_glued_to_text() {
        assert_eq!(prefix_len("2026年の動向", 1), None);
        assert_eq!(prefix_len("5G", 1), None);
        assert_eq!(prefix_len("1.5GHz", 1), None);
        assert_eq!(prefix_len("1.x", 1), None);
        assert_eq!(prefix_len("..", 1), None);
        assert_eq!(prefix_len("text 1.", 1), None);
    }

    #[test]
    fn honours_the_least_number_of_parts() {
        assert_eq!(prefix_len("3 apples", 2), None);
        assert_eq!(prefix_len("3. apples", 2), None);
        assert_eq!(prefix_len("3.1 apples", 2), Some(4));
    }

    #[test]
    fn section_numbers_have_the_shape_of_their_level_and_style() {
        assert_eq!(section_number_len("1. Intro", 1, true), Some(3));
        assert_eq!(section_number_len("1 Intro", 1, false), Some(2));
        assert_eq!(
            section_number_len("1.2.3.　全角", 3, true),
            Some("1.2.3.　".len())
        );
        assert_eq!(section_number_len("10.2", 2, false), Some(4));
        assert_eq!(section_number_len("2.", 1, true), Some(2));
        // The other style, more or fewer parts, or text right after the number.
        assert_eq!(section_number_len("1 Intro", 1, true), None);
        assert_eq!(section_number_len("1. Intro", 1, false), None);
        assert_eq!(section_number_len("3.4 GHz", 3, false), None);
        assert_eq!(section_number_len("3.4 GHz", 1, false), None);
        assert_eq!(section_number_len("1.2.3 x", 2, false), None);
        assert_eq!(section_number_len("1.5GHz", 2, false), None);
        assert_eq!(section_number_len("2026年", 1, false), None);
    }
}

#[cfg(kani)]
mod proofs {
    use super::{prefix_len, section_number_len};

    /// Four ASCII bytes out of the ones that matter to numbers: digits, the dot, a blank, a
    /// letter and a line break. Bytes, not a `String`: building a string of symbolic content
    /// takes Kani minutes. Symbolic non-ASCII characters are just as slow, so the ideographic
    /// space is covered by the unit tests.
    fn any_bytes() -> [u8; 4] {
        let bytes: [u8; 4] = kani::any();
        for b in bytes {
            kani::assume(matches!(b, b'0' | b'7' | b'.' | b' ' | b'a' | b'\n'));
        }
        bytes
    }

    fn is_blank(c: char) -> bool {
        c.is_whitespace() && c != '\n'
    }

    /// For any four characters of the alphabet above, a paragraph number prefix is digits,
    /// dots and the blanks after them, nothing else: it starts with a digit, ends on a
    /// character boundary, and is followed by a line break or the end of the text unless it
    /// ends with a blank.
    #[kani::proof]
    #[kani::unwind(8)]
    fn prefix_is_digits_dots_and_blanks_only() {
        let bytes = any_bytes();
        let s = std::str::from_utf8(&bytes).unwrap();
        let min_parts: usize = kani::any();
        kani::assume((1..=2).contains(&min_parts));
        if let Some(n) = prefix_len(s, min_parts) {
            assert!(n <= s.len() && s.is_char_boundary(n));
            let prefix = &s[..n];
            assert!(prefix.starts_with(|c: char| c.is_ascii_digit()));
            assert!(
                prefix
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.' || is_blank(c))
            );
            assert!(prefix.ends_with(is_blank) || n == s.len() || matches!(s.as_bytes()[n], b'\n'));
        }
    }

    /// A section number of `parts` parts has exactly `parts - 1` dots inside it, one more when
    /// dotted, ends with a digit (a dot when dotted) before its blanks, and takes nothing else.
    #[kani::proof]
    #[kani::unwind(8)]
    fn section_number_has_the_shape_it_was_asked_for() {
        let bytes = any_bytes();
        let s = std::str::from_utf8(&bytes).unwrap();
        let parts: usize = kani::any();
        kani::assume((1..=2).contains(&parts));
        let dotted: bool = kani::any();
        if let Some(n) = section_number_len(s, parts, dotted) {
            assert!(n <= s.len() && s.is_char_boundary(n));
            // Digits and dots, then blanks: count the dots in the number and find where it ends.
            let bytes = &s.as_bytes()[..n];
            let mut end = n;
            while end > 0 && bytes[end - 1] == b' ' {
                end -= 1;
            }
            let mut dots = 0;
            for &b in &bytes[..end] {
                assert!(b.is_ascii_digit() || b == b'.');
                dots += usize::from(b == b'.');
            }
            assert!(dots == parts - 1 + usize::from(dotted));
            assert!(end > 0 && bytes[0].is_ascii_digit());
            assert!(if dotted {
                bytes[end - 1] == b'.'
            } else {
                bytes[end - 1].is_ascii_digit()
            });
        }
    }

    /// A text that does not start with an ASCII digit has no number, whatever follows
    /// (two arbitrary ASCII bytes).
    #[kani::proof]
    #[kani::unwind(6)]
    fn text_without_a_leading_digit_has_no_number() {
        let bytes: [u8; 2] = kani::any();
        kani::assume(bytes[0].is_ascii() && bytes[1].is_ascii() && !bytes[0].is_ascii_digit());
        let s = std::str::from_utf8(&bytes).unwrap();
        let parts: usize = kani::any();
        kani::assume((1..=3).contains(&parts));
        assert!(prefix_len(s, parts).is_none());
        assert!(section_number_len(s, parts, kani::any()).is_none());
    }

    /// A number glued to text, as in `5G` or `2026年`, is not a number.
    #[kani::proof]
    #[kani::unwind(6)]
    fn number_glued_to_text_is_not_a_number() {
        let bytes: [u8; 2] = kani::any();
        let (d, c) = (bytes[0], bytes[1]);
        kani::assume(d.is_ascii_digit());
        kani::assume(c < 0x80 && !(c as char).is_whitespace() && !c.is_ascii_digit() && c != b'.');
        let s = std::str::from_utf8(&bytes).unwrap();
        assert!(prefix_len(s, 1).is_none());
        assert!(section_number_len(s, 1, false).is_none());
    }
}
