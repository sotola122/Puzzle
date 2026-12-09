use regex::Regex;

use super::{Ctx, Rule, Violation};
use crate::doc::Kind;

/// `ja-nakaguro-or-halfwidth-space-between-katakana`: no full-width space
/// between katakana.
pub(crate) struct KatakanaSpace {
    name: String,
    re: Regex,
}

impl KatakanaSpace {
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            re: crate::static_regex("[ァ-ヶー]([^\\[ァ-ヶー])[ァ-ヶー]"),
        }
    }
}

impl Rule for KatakanaSpace {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || !doc.is_plain_str(i) {
                continue;
            }
            let text = doc.slice(node);
            for caps in self.re.captures_iter(text) {
                let group = crate::group(&caps, 1);
                if group.as_str() == "\u{3000}" {
                    out.push(Violation {
                        index: node.start + group.start(),
                        message: "カタカナ語間は中黒（・）または半角スペースを用いてカタカナ語を区切ります"
                            .into(),
                        fix: None,
                    });
                }
            }
        }
    }
}
