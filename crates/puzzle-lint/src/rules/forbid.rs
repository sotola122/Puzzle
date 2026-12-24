//! `forbid`: the words of `[[lint.forbid]]`.

use fancy_regex::Regex;

use super::{Ctx, Rule, Violation};
use crate::doc::Kind;
use crate::jsre;

/// One entry of the list.
pub(crate) struct Forbid {
    name: String,
    regex: Regex,
    message: String,
}

impl Forbid {
    pub(crate) fn new(name: String, pattern: &str, message: &str) -> Result<Self, String> {
        Ok(Self {
            name,
            regex: jsre::pattern_regex(pattern)?,
            message: message.to_string(),
        })
    }
}

impl Rule for Forbid {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        for node in ctx.doc.nodes.iter().filter(|n| n.kind == Kind::Text) {
            for found in self.regex.find_iter(ctx.doc.slice(node)).flatten() {
                if found.as_str().is_empty() {
                    continue;
                }
                let first = found.as_str().lines().next().unwrap_or_default();
                out.push(Violation {
                    index: node.start + found.start(),
                    message: format!("{first}: {}", self.message),
                    fix: None,
                });
            }
        }
    }
}
