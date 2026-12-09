use regex::Regex;

use super::{Ctx, JAPANESE, Rule, Violation};
use crate::doc::Kind;
use crate::fixer::Fix;

/// `ja-no-space-between-full-width`: no half-width space between two
/// full-width characters.
///
/// A match that is katakana, a space and katakana is a compound and is
/// skipped (3.1.0).
pub(crate) struct NoSpaceBetweenFullWidth {
    name: String,
    re: Regex,
    katakana: Regex,
}

impl NoSpaceBetweenFullWidth {
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            re: crate::static_regex(&format!("(?:{JAPANESE})( )(?:{JAPANESE})")),
            katakana: crate::static_regex("[ァ-ヶ]( )[ァ-ヶ]"),
        }
    }
}

impl Rule for NoSpaceBetweenFullWidth {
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
                if self.katakana.is_match(crate::group(&caps, 0).as_str()) {
                    continue;
                }
                let (start, end) = (node.start + g.start(), node.start + g.end());
                out.push(Violation {
                    index: start,
                    message: "原則として、全角文字どうしの間にスペースを入れません。".into(),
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
