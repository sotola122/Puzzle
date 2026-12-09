//! Diagnostic positions: a forward search in the assembled text.

use puzzle_diag::Span;

use crate::assemble::LineMap;

/// Finds where something came from. Searches go forward from the last hit, because
/// diagnostics are produced in document order.
pub(super) struct Locator<'a> {
    lines: Vec<&'a str>,
    map: &'a LineMap,
    cursor: usize,
}

impl<'a> Locator<'a> {
    pub(super) fn new(text: &'a str, map: &'a LineMap) -> Self {
        Locator {
            lines: text.split('\n').collect(),
            map,
            cursor: 0,
        }
    }

    /// The position of the first line of `needle` at or after the last hit.
    pub(super) fn find(&mut self, needle: &str) -> Option<Span> {
        let needle = needle.lines().next()?.trim();
        if needle.is_empty() {
            return None;
        }
        for (i, line) in self.lines.iter().enumerate().skip(self.cursor) {
            if let Some(at) = line.find(needle) {
                self.cursor = i;
                let column = line[..at].chars().count() as u32 + 1;
                return self.map.span(i as u32 + 1, column);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assemble::Assembled;

    #[test]
    fn searches_forward_only() {
        let a = Assembled::from_text("x <kbd>\nplain\n<kbd> again <kbd>\n");
        let mut l = Locator::new(&a.text, &a.map);
        let s = l.find("<kbd>").unwrap();
        assert_eq!((s.line, s.column), (1, 3));
        let s = l.find("<kbd>").unwrap();
        assert_eq!((s.line, s.column), (1, 3), "same line is searched again");
        let s = l.find("again").unwrap();
        assert_eq!((s.line, s.column), (3, 7));
        assert!(l.find("plain").is_none());
        assert!(l.find("").is_none());
    }
}
