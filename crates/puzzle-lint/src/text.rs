//! Positions and character helpers.
//!
//! Rules work on byte offsets into the source. Line and column are computed
//! at the end, with the column counted in UTF-16 units as textlint does.

/// Byte offsets of the start of every line.
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub(crate) fn new(src: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            src.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i + 1),
        );
        Self { starts }
    }

    /// 1-based line and UTF-16 column of a byte offset.
    pub(crate) fn position(&self, src: &str, byte: usize) -> (u32, u32) {
        let byte = byte.min(src.len());
        let line = self.starts.partition_point(|s| *s <= byte) - 1;
        let start = self.starts[line];
        let mut end = byte;
        while !src.is_char_boundary(end) {
            end -= 1;
        }
        let column = src[start..end].encode_utf16().count();
        (line as u32 + 1, column as u32 + 1)
    }
}

impl LineIndex {
    /// The byte offset of a 1-based line and column in characters, kept inside
    /// the line.
    pub(crate) fn offset(&self, src: &str, line: u32, column: u32) -> usize {
        let line = (line.max(1) as usize - 1).min(self.starts.len() - 1);
        let start = self.starts[line];
        let text = src[start..].lines().next().unwrap_or_default();
        let before = column.max(1) as usize - 1;
        start
            + text
                .char_indices()
                .nth(before)
                .map_or(text.len(), |(i, _)| i)
    }
}

/// Start of the character that ends at `pos`, or 0.
pub(crate) fn prev_char_start(src: &str, pos: usize) -> usize {
    src[..pos].char_indices().next_back().map_or(0, |(i, _)| i)
}

/// End of the character that starts at `pos`, or `pos` at the end of the text.
pub(crate) fn next_char_end(src: &str, pos: usize) -> usize {
    src[pos..]
        .chars()
        .next()
        .map_or(pos, |c| pos + c.len_utf8())
}

/// The character `n` characters after the one at `pos`.
pub(crate) fn char_after(src: &str, pos: usize, n: usize) -> Option<char> {
    src[pos..].chars().nth(n)
}

/// Length of `s` in UTF-16 units.
pub(crate) fn u16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Byte offset in `s` of the UTF-16 offset `units`. Offsets past the end give
/// `s.len()`, and an offset inside a surrogate pair gives the next character.
pub(crate) fn byte_at_u16(s: &str, units: usize) -> usize {
    let mut seen = 0;
    for (i, c) in s.char_indices() {
        if seen >= units {
            return i;
        }
        seen += c.len_utf16();
    }
    s.len()
}
