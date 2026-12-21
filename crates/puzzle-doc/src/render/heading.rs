//! Transform 8: source numbers in headings; and the heading levels of the output.

use puzzle_diag::{Diagnostic, codes};
use weavon_ast::{Attr, Block, Inline};

use super::Ctx;
use crate::document::Format;

/// Length of a section number of `parts` parts at the start of `s` (`1.2.` when
/// `dotted`, `1.2` otherwise) with the blanks after it. The number must be
/// followed by a blank or the end. The same rule as `puzzle-fmt`'s
/// `section_number_len`, so that `format` and the build agree on what a source
/// number is.
fn number_len(s: &str, parts: usize, dotted: bool) -> Option<usize> {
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
    let blanks: usize = s[i..]
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum();
    (blanks > 0 || i == s.len()).then_some(i + blanks)
}

/// The length of the source numbers (and the blanks after them) at the start of `text`.
fn number_prefix(text: &str, parts: usize, dotted: bool) -> usize {
    let mut start = 0;
    while let Some(len) = number_len(&text[start..], parts, dotted) {
        start += len;
    }
    start
}

/// [`strip_number`] on the Markdown source of a heading's text: the same numbers are
/// removed, and the rest is kept as written.
pub(crate) fn strip_number_text(source: &str, parts: usize, dotted: bool) -> &str {
    &source[number_prefix(source, parts, dotted)..]
}

/// Removes the leading source numbers (`1.2.3. `) of a heading whose numbers
/// have `parts` parts. A number of another shape (`3.4 GHz` on an H4) is part
/// of the title. The id is not changed.
pub(crate) fn strip_number(inlines: Vec<Inline>, parts: usize, dotted: bool) -> Vec<Inline> {
    let lead = inlines
        .iter()
        .take_while(|i| matches!(i, Inline::Str(_) | Inline::Space))
        .count();
    let text: String = inlines[..lead]
        .iter()
        .map(|i| match i {
            Inline::Str(s) => s.as_str(),
            _ => " ",
        })
        .collect();
    let start = number_prefix(&text, parts, dotted);
    if start == 0 {
        return inlines;
    }
    let mut out: Vec<Inline> = Vec::new();
    for (k, word) in text[start..].split(' ').enumerate() {
        if k > 0 {
            out.push(Inline::Space);
        }
        if !word.is_empty() {
            out.push(Inline::Str(word.into()));
        }
    }
    out.extend(inlines.into_iter().skip(lead));
    out
}

impl Ctx<'_> {
    pub(super) fn heading(&mut self, h: (i64, Attr, Vec<Inline>)) -> Block {
        let (level, attr, inlines) = h;
        // An H1 after the first is a chapter: its numbers have one part, as an H2's.
        let parts = (level.clamp(2, 6) - 1) as usize;
        let inlines = strip_number(self.inlines(inlines), parts, self.opts.numbering.dotted);
        if level == 1 && !self.extra_h1 {
            self.extra_h1 = true;
            self.diags.push(Diagnostic::new(
                codes::W_DOC_EXTRA_H1,
                "more than one H1; treated as chapters",
            ));
        }
        if level == 2 && Self::plain(&inlines) == "目次" {
            self.toc_heading = true;
        }
        // Typst: `=` is a chapter, so H2 becomes level 1. HTML keeps H2: the
        // title is the `<h1>` that puzzle-html writes.
        let (out_level, chapter_level) = match self.fmt {
            Format::Typst => ((level - 1).max(1), 1),
            Format::Html => (level.max(2), 2),
        };
        self.heading_levels
            .push((out_level - chapter_level + 1).clamp(1, 6) as u8);
        Block::header(out_level, attr, inlines)
    }

    /// Whether Typst gets a table of contents.
    pub(super) fn typst_has_toc(&self) -> bool {
        self.opts.toc.enabled
            && !self.toc_heading
            && self
                .heading_levels
                .iter()
                .any(|l| *l <= self.opts.toc.depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inl(words: &[&str]) -> Vec<Inline> {
        let mut v = Vec::new();
        for (i, w) in words.iter().enumerate() {
            if i > 0 {
                v.push(Inline::Space);
            }
            v.push(Inline::Str((*w).into()));
        }
        v
    }

    fn text(v: &[Inline]) -> String {
        weavon_core::shared::stringify(v).to_string()
    }

    #[test]
    fn strips_numbers() {
        assert_eq!(text(&strip_number(inl(&["1.", "概要"]), 1, true)), "概要");
        assert_eq!(
            text(&strip_number(inl(&["1.1.", "用語", "と", "定義"]), 2, true)),
            "用語 と 定義"
        );
        assert_eq!(
            text(&strip_number(inl(&["4.5.1", "細目"]), 3, false)),
            "細目"
        );
        assert_eq!(text(&strip_number(inl(&["概要"]), 1, true)), "概要");
        assert_eq!(
            text(&strip_number(inl(&["Overview", "1."]), 1, true)),
            "Overview 1."
        );
    }

    #[test]
    fn keeps_numbers_of_another_shape() {
        let ghz = inl(&["3.4", "GHz"]);
        assert_eq!(text(&strip_number(ghz.clone(), 3, false)), "3.4 GHz");
        assert_eq!(text(&strip_number(ghz, 1, false)), "3.4 GHz");
        assert_eq!(text(&strip_number(inl(&["5", "GHz"]), 1, true)), "5 GHz");
        assert_eq!(
            text(&strip_number(inl(&["1.", "1.", "概要"]), 1, true)),
            "概要"
        );
    }

    #[test]
    fn number_without_text_leaves_nothing_and_later_inlines_stay() {
        assert_eq!(
            strip_number(inl(&["2."]), 1, true),
            [] as [weavon_ast::Inline; 0]
        );
        let v = vec![
            Inline::Str("3.".into()),
            Inline::Space,
            Inline::Strong(vec![Inline::Str("太".into())]),
        ];
        let out = strip_number(v, 1, true);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], Inline::Strong(_)));
    }
}
