use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use serde_json::{Map, Value};

use super::{Ctx, JAPANESE, Rule, Violation};
use crate::doc::Kind;
use crate::fixer::Fix;
use crate::text::{char_after, next_char_end};

#[derive(Clone, Copy, Default)]
struct SpaceOption {
    alphabets: bool,
    numbers: bool,
    punctuation: bool,
}

/// `ja-space-between-half-and-full-width`.
pub(crate) struct HalfAndFullWidth {
    name: String,
    space: SpaceOption,
    lint_styled_node: bool,
    allows: Vec<FancyRegex>,
    // `never`: no space between half-width and full-width characters.
    never: [Regex; 2],
    // `always`: a space is needed. Built from the options.
    always: [Regex; 2],
}

fn parse_space(options: &Map<String, Value>) -> Result<SpaceOption, String> {
    let except_punctuation = options.get("exceptPunctuation").and_then(Value::as_bool);
    match options.get("space") {
        Some(Value::String(s)) if s == "always" => Ok(SpaceOption {
            alphabets: true,
            numbers: true,
            punctuation: except_punctuation == Some(false),
        }),
        Some(Value::String(s)) if s == "never" => Ok(SpaceOption {
            punctuation: except_punctuation == Some(false),
            ..SpaceOption::default()
        }),
        Some(Value::String(_)) => {
            Err("\"space\" options should be \"always\", \"never\" or an array.".into())
        }
        Some(Value::Array(items)) => {
            let mut space = SpaceOption::default();
            for item in items {
                match item.as_str() {
                    Some("alphabets") => space.alphabets = true,
                    Some("numbers") => space.numbers = true,
                    Some("punctuation") => space.punctuation = true,
                    _ => {
                        return Err(
                            "Only \"alphabets\", \"numbers\", \"punctuation\" can be included in the array."
                                .into(),
                        );
                    }
                }
            }
            Ok(space)
        }
        _ => Ok(SpaceOption::default()),
    }
}

impl HalfAndFullWidth {
    pub(crate) fn new(name: String, options: Option<&Map<String, Value>>) -> Result<Self, String> {
        let empty = Map::new();
        let options = options.unwrap_or(&empty);
        let space = parse_space(options)?;
        let lint_styled_node = options
            .get("lintStyledNode")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut allows = Vec::new();
        if let Some(Value::Array(items)) = options.get("allows") {
            for item in items.iter().filter_map(Value::as_str) {
                allows.push(crate::jsre::pattern_regex(item)?);
            }
        }
        let zen = format!("[、。]|{JAPANESE}");
        let class = format!(
            "[{}{}]",
            if space.alphabets { "A-Za-z" } else { "" },
            if space.numbers { "0-9" } else { "" }
        );
        let build = |p: String| Regex::new(&p).map_err(|e| e.to_string());
        let never = [
            build(format!("[A-Za-z0-9]([ \u{3000}])(?:{zen})"))?,
            build(format!("(?:{zen})([ \u{3000}])[A-Za-z0-9]"))?,
        ];
        let always = if class == "[]" {
            // No class to look for: never used, `never` applies.
            never.clone()
        } else {
            [
                build(format!("({class})(?:{zen})"))?,
                build(format!("({zen}){class}"))?,
            ]
        };
        Ok(Self {
            name,
            space,
            lint_styled_node,
            allows,
            never,
            always,
        })
    }

    fn no_space_mode(&self) -> bool {
        !self.space.alphabets && !self.space.numbers
    }

    /// `createFilter`: drops matches whose target character is a punctuation
    /// mark (unless punctuation is checked) or that start inside an allowed
    /// text.
    fn keep(&self, text: &str, allowed: &[(usize, usize)], start: usize, padding: usize) -> bool {
        let Some(target) = char_after(text, start, padding) else {
            return false;
        };
        if !self.space.punctuation && matches!(target, '。' | '、') {
            return false;
        }
        !allowed.iter().any(|&(s, e)| s <= start && start <= e)
    }
}

impl Rule for HalfAndFullWidth {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        true
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        for (i, node) in doc.nodes.iter().enumerate() {
            if node.kind != Kind::Text || !(self.lint_styled_node || doc.is_plain_str(i)) {
                continue;
            }
            let text = doc.slice(node);
            let mut allowed = Vec::new();
            for re in &self.allows {
                for m in re.find_iter(text).flatten() {
                    allowed.push((m.start(), m.end()));
                }
            }
            if self.no_space_mode() {
                // Han then Zen: the target is the character after the space.
                for (re, padding) in [(&self.never[0], 2), (&self.never[1], 0)] {
                    for caps in re.captures_iter(text) {
                        let (whole, g) = (crate::group(&caps, 0), crate::group(&caps, 1));
                        if !self.keep(text, &allowed, whole.start(), padding) {
                            continue;
                        }
                        let (start, end) = (node.start + g.start(), node.start + g.end());
                        out.push(Violation {
                            index: start,
                            message: "原則として、全角文字と半角文字の間にスペースを入れません。"
                                .into(),
                            fix: Some(Fix {
                                start,
                                end,
                                text: String::new(),
                            }),
                        });
                    }
                }
            } else {
                for (re, padding) in [(&self.always[0], 1), (&self.always[1], 0)] {
                    for caps in re.captures_iter(text) {
                        let whole = crate::group(&caps, 0);
                        if !self.keep(text, &allowed, whole.start(), padding) {
                            continue;
                        }
                        let start = node.start + whole.start();
                        let after = next_char_end(doc.src, start);
                        out.push(Violation {
                            index: start,
                            message: "原則として、全角文字と半角文字の間にスペースを入れます。"
                                .into(),
                            fix: Some(Fix {
                                start: after,
                                end: after,
                                text: " ".into(),
                            }),
                        });
                    }
                }
            }
        }
    }
}
