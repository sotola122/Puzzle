use serde_json::{Map, Value};

use super::{Ctx, Rule, Violation, is_japanese_unit};
use crate::doc::Kind;
use crate::fixer::Fix;
use crate::text::{next_char_end, prev_char_start};

/// `ja-space-around-code`, `-emphasis`, `-link` and `-strong`: spaces between
/// an inline element and the Japanese text next to it.
///
/// The checks follow the packages' code closely, including how they look at
/// two characters of padding around the node, because the findings depend on
/// it at the start and end of the text.
pub(crate) struct SpaceAround {
    name: String,
    kind: Kind,
    /// "インラインコード", "強調", "リンク" or "強い強調".
    label: &'static str,
    before: bool,
    after: bool,
    /// Emphasis and strong: the text is parsed the markdown-cjk-friendly way.
    cjk_friendly: bool,
}

impl SpaceAround {
    pub(crate) fn code(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self::new(name, Kind::InlineCode, "インラインコード", options)
    }

    pub(crate) fn emphasis(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self::new(name, Kind::Emphasis, "強調", options)
    }

    pub(crate) fn link(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self::new(name, Kind::Link, "リンク", options)
    }

    pub(crate) fn strong(name: String, options: Option<&Map<String, Value>>) -> Self {
        Self::new(name, Kind::Strong, "強い強調", options)
    }

    fn new(
        name: String,
        kind: Kind,
        label: &'static str,
        options: Option<&Map<String, Value>>,
    ) -> Self {
        let flag = |key: &str| {
            options
                .and_then(|o| o.get(key))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        Self {
            name,
            kind,
            label,
            before: flag("before"),
            after: flag("after"),
            cjk_friendly: flag("cjkFriendlyEmphasis"),
        }
    }
}

impl SpaceAround {
    /// Whether the markup still parses as emphasis once the space beside it is
    /// gone (3.1.0). `_` never does next to a letter; `*` does not when its
    /// inside edge is punctuation and the outside edge a letter, unless the
    /// text is parsed the markdown-cjk-friendly way.
    fn can_remove_space(&self, node: &[char]) -> (bool, bool) {
        if !matches!(self.kind, Kind::Emphasis | Kind::Strong) {
            return (true, true);
        }
        let delimiter = node.first().copied();
        if delimiter == Some('_') {
            return (false, false);
        }
        let count = node.iter().take_while(|c| Some(**c) == delimiter).count();
        let punct = |c: Option<char>| c.is_some_and(|c| c.len_utf16() == 1 && is_punctuation(c));
        let before = self.cjk_friendly || !punct(node.get(count).copied());
        let after = self.cjk_friendly
            || !punct(
                node.len()
                    .checked_sub(1 + count)
                    .and_then(|i| node.get(i).copied()),
            );
        (before, after)
    }
}

/// `CommonMark`'s "Unicode punctuation character": general category P or S.
fn is_punctuation(c: char) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| crate::static_regex("^[\\p{P}\\p{S}]$"));
    RE.is_match(c.encode_utf8(&mut [0; 4]))
}

impl Rule for SpaceAround {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let src = doc.src;
        for node in doc.nodes.iter().filter(|n| n.kind == self.kind) {
            let (start, end) = (node.start, node.end);
            let node_chars: Vec<char> = src[start..end].chars().collect();
            // Up to two characters before and after, like `getSource(node, 2, 2)`.
            let mut padded: Vec<char> = {
                let mut before: Vec<char> = src[..start].chars().rev().take(2).collect();
                before.reverse();
                before
            };
            padded.extend(&node_chars);
            padded.extend(src[end..].chars().take(2));
            let len = padded.len();
            if len == 0 {
                continue;
            }
            let at = |i: usize| padded.get(i).copied();
            let before_char = at(1);
            let before_before = at(0);
            let after_char = len.checked_sub(2).and_then(at);
            let after_after = at(len - 1);
            let exist_before = node_chars.first().copied() != before_char;
            let exist_after = node_chars.get(len - 1).copied() != after_char;
            let japanese = |c: Option<char>| c.is_some_and(is_japanese_unit);
            let (can_remove_before, can_remove_after) = self.can_remove_space(&node_chars);

            if exist_before {
                let before_start = prev_char_start(src, start);
                if self.before {
                    if before_char != Some(' ') && japanese(before_char) {
                        out.push(Violation {
                            index: before_start,
                            message: format!("{}の前にスペースを入れてください。", self.label),
                            fix: Some(Fix {
                                start,
                                end: start,
                                text: " ".into(),
                            }),
                        });
                    }
                } else if before_char == Some(' ') && japanese(before_before) && can_remove_before {
                    out.push(Violation {
                        index: before_start,
                        message: format!("{}の前にスペースを入れません。", self.label),
                        fix: Some(Fix {
                            start: before_start,
                            end: start,
                            text: String::new(),
                        }),
                    });
                }
            }
            if exist_after {
                if self.after {
                    if after_char != Some(' ') && japanese(after_char) {
                        out.push(Violation {
                            index: end,
                            message: format!("{}の後にスペースを入れてください。", self.label),
                            fix: Some(Fix {
                                start: end,
                                end,
                                text: " ".into(),
                            }),
                        });
                    }
                } else if after_char == Some(' ') && japanese(after_after) && can_remove_after {
                    let space_end = if src[end..].starts_with(' ') {
                        end + 1
                    } else {
                        end
                    };
                    out.push(Violation {
                        index: next_char_end(src, end),
                        message: format!("{}の後にスペースを入れません。", self.label),
                        fix: Some(Fix {
                            start: end,
                            end: space_end,
                            text: String::new(),
                        }),
                    });
                }
            }
        }
    }
}
