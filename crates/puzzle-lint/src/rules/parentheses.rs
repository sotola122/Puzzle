use regex::Regex;

use super::{Ctx, Rule, Violation};
use crate::doc::Kind;
use crate::fixer::Fix;

const BRACKETS: [&str; 10] = ["\\[", "\\]", "（", "）", "［", "］", "「", "」", "『", "』"];
const MESSAGE: &str = "かっこの外側、内側ともにスペースを入れません。";

/// `ja-no-space-around-parentheses`: no space inside or outside brackets.
/// Follows 3.1.0, which skips the indentation of continuation lines.
pub(crate) struct NoSpaceAroundParentheses {
    name: String,
    left: Vec<Regex>,
    right: Vec<Regex>,
}

impl NoSpaceAroundParentheses {
    pub(crate) fn new(name: String) -> Self {
        let build = |f: &dyn Fn(&str) -> String| -> Vec<Regex> {
            BRACKETS
                .iter()
                .map(|b| crate::static_regex(&f(b)))
                .collect()
        };
        Self {
            name,
            left: build(&|b| format!("([ \u{3000}]){b}")),
            right: build(&|b| format!("{b}([ \u{3000}])")),
        }
    }
}

impl Rule for NoSpaceAroundParentheses {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || !doc.is_plain_str(i) {
                continue;
            }
            let text = doc.slice(node);
            for (side, re) in self
                .left
                .iter()
                .map(|re| (true, re))
                .chain(self.right.iter().map(|re| (false, re)))
            {
                for caps in re.captures_iter(text) {
                    let g = crate::group(&caps, 1);
                    if side && is_indentation(text, g.start(), g.end()) {
                        continue;
                    }
                    let (start, end) = (node.start + g.start(), node.start + g.end());
                    out.push(Violation {
                        index: start,
                        message: MESSAGE.into(),
                        fix: Some(Fix {
                            start,
                            end,
                            text: String::new(),
                        }),
                    });
                }
            }
        }
    }
}

/// Whether the space at `start..end` belongs to the indentation of a line
/// that continues a list item: `getSource` of a text node keeps it, but it is
/// not a space of the sentence (3.1.0).
fn is_indentation(text: &str, start: usize, end: usize) -> bool {
    match text[..start].rfind('\n') {
        None => false,
        Some(newline) => text[newline + 1..end]
            .chars()
            .all(|c| c == ' ' || c == '\t'),
    }
}
