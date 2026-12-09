use regex::Regex;

use super::{Ctx, Rule, Violation};
use crate::doc::Kind;
use crate::fixer::Fix;

/// `ja-space-after-exclamation` and `ja-space-after-question`: a half-width
/// space after `！` or `？` that is followed by another sentence becomes a
/// full-width space.
pub(crate) struct SpaceAfterMark {
    name: String,
    re: Regex,
    message: &'static str,
}

impl SpaceAfterMark {
    pub(crate) fn exclamation(name: String) -> Self {
        Self::new(
            name,
            "！( )[^\\n]",
            "文末に感嘆符を使用し、後に別の文が続く場合は、直後に全角スペースを挿入します。",
        )
    }

    pub(crate) fn question(name: String) -> Self {
        Self::new(
            name,
            "？( )[^\\n]",
            "文末に疑問符を使用し、後に別の文が続く場合は、直後に全角スペースを挿入します。",
        )
    }

    fn new(name: String, pattern: &str, message: &'static str) -> Self {
        Self {
            name,
            re: crate::static_regex(pattern),
            message,
        }
    }
}

impl Rule for SpaceAfterMark {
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
            for caps in self.re.captures_iter(text) {
                let g = crate::group(&caps, 1);
                let (start, end) = (node.start + g.start(), node.start + g.end());
                out.push(Violation {
                    index: start,
                    message: self.message.into(),
                    fix: Some(Fix {
                        start,
                        end,
                        text: "\u{3000}".into(),
                    }),
                });
            }
        }
    }
}
