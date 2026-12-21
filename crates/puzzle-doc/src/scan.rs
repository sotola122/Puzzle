//! Line scanning shared by `assemble` and `parse`: fenced code blocks.

/// An opening or closing fence line.
struct FenceLine<'a> {
    marker: char,
    len: usize,
    /// What follows the marker run, trimmed.
    rest: &'a str,
}

fn fence_line(line: &str) -> Option<FenceLine<'_>> {
    let t = line.trim_start();
    let marker = t.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let len = t.chars().take_while(|c| *c == marker).count();
    if len < 3 {
        return None;
    }
    let rest = &t[len..];
    if marker == '`' && rest.contains('`') {
        return None;
    }
    Some(FenceLine {
        marker,
        len,
        rest: rest.trim(),
    })
}

/// The marker, run length and info string of a fence line. Only meaningful for an
/// opening line.
pub(crate) fn fence_parts(line: &str) -> Option<(char, usize, &str)> {
    let f = fence_line(line)?;
    Some((f.marker, f.len, f.rest))
}

/// The info string of a fence line (what follows the marker run, trimmed), or `None` when
/// `line` is not a fence line. Only meaningful for an opening line.
pub(crate) fn opening_info(line: &str) -> Option<&str> {
    fence_line(line).map(|f| f.rest)
}

/// How a line relates to the fenced code blocks around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// Outside any fence.
    Outside,
    /// An opening or closing fence line.
    Delimiter,
    /// Inside a fence. `html` is true for an `html` fence.
    Inside { html: bool },
}

struct Open {
    marker: char,
    len: usize,
    html: bool,
}

/// Tracks fence state line by line.
#[derive(Default)]
pub(crate) struct Fences {
    open: Option<Open>,
}

impl Fences {
    pub(crate) fn step(&mut self, line: &str) -> LineKind {
        let fence = fence_line(line);
        match (&self.open, fence) {
            (None, Some(f)) => {
                let html = f.rest.split_whitespace().next() == Some("html");
                self.open = Some(Open {
                    marker: f.marker,
                    len: f.len,
                    html,
                });
                LineKind::Delimiter
            }
            (Some(open), Some(f))
                if f.marker == open.marker && f.len >= open.len && f.rest.is_empty() =>
            {
                self.open = None;
                LineKind::Delimiter
            }
            (Some(open), _) => LineKind::Inside { html: open.html },
            (None, None) => LineKind::Outside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lines: &[&str]) -> Vec<LineKind> {
        let mut f = Fences::default();
        lines.iter().map(|l| f.step(l)).collect()
    }

    #[test]
    fn fence_needs_matching_marker_and_length() {
        use LineKind::*;
        let k = kinds(&["````c", "```", "x", "````", "after"]);
        assert_eq!(
            k,
            [
                Delimiter,
                Inside { html: false },
                Inside { html: false },
                Delimiter,
                Outside
            ]
        );
        let k = kinds(&["~~~", "```", "~~~", "y"]);
        assert_eq!(k, [Delimiter, Inside { html: false }, Delimiter, Outside]);
    }

    #[test]
    fn html_fence_and_indent() {
        use LineKind::*;
        assert_eq!(
            kinds(&["    ```html", "<img>", "    ```"]),
            [Delimiter, Inside { html: true }, Delimiter]
        );
    }

    #[test]
    fn backtick_info_with_backtick_is_not_a_fence() {
        assert_eq!(kinds(&["``` a`b"]), [LineKind::Outside]);
    }

    #[test]
    fn closing_fence_cannot_carry_text() {
        use LineKind::*;
        assert_eq!(
            kinds(&["```", "``` x", "```"]),
            [Delimiter, Inside { html: false }, Delimiter]
        );
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    const INCLUDE: &str = "[include](a.md)";

    fn fence(marker: char, len: usize, info: &str, indent: usize) -> String {
        let mut s = String::new();
        for _ in 0..indent {
            s.push(' ');
        }
        for _ in 0..len {
            s.push(marker);
        }
        s.push_str(info);
        s
    }

    /// A fence of either marker, length 3 or 5, and info string `html` or `rust` swallows
    /// include lines, and stays open for a shorter run, another marker, or a run followed by
    /// text.
    #[kani::proof]
    #[kani::unwind(12)]
    fn fences_swallow_include_lines() {
        for marker in ['`', '~'] {
            let other = if marker == '`' { '~' } else { '`' };
            for len in [3, 5] {
                for html in [false, true] {
                    let info = if html { "html" } else { "rust" };
                    let inside = LineKind::Inside { html };
                    let mut fences = Fences::default();
                    assert!(fences.step(&fence(marker, len, info, 0)) == LineKind::Delimiter);
                    assert!(fences.step(INCLUDE) == inside);
                    assert!(fences.step(&fence(marker, len - 1, "", 0)) == inside);
                    assert!(fences.step(&fence(other, len, "", 0)) == inside);
                    assert!(fences.step(&fence(marker, len, "x", 0)) == inside);
                    assert!(fences.step(INCLUDE) == inside);
                }
            }
        }
    }

    /// A run of the opening marker at least as long as the opening one, indented by 0 or 3
    /// spaces and with nothing after it, closes the fence; include lines are expanded again.
    #[kani::proof]
    #[kani::unwind(12)]
    fn the_matching_close_ends_the_fence() {
        for marker in ['`', '~'] {
            for len in [3, 4] {
                for close in [len, len + 2] {
                    for indent in [0, 3] {
                        let mut fences = Fences::default();
                        fences.step(&fence(marker, len, "", indent));
                        assert!(
                            fences.step(&fence(marker, close, "", indent)) == LineKind::Delimiter
                        );
                        assert!(fences.step(INCLUDE) == LineKind::Outside);
                    }
                }
            }
        }
    }
}
