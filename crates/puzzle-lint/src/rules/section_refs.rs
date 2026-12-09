use regex::Regex;

use super::{Ctx, Rule, Violation};

/// `validate-section-refs`: the `§` sign must not be used for section
/// references. Reads the file line by line, outside code fences, without the
/// Markdown tree.
pub(crate) struct SectionRefs {
    inline_code: Regex,
    link: Regex,
    url_before: Regex,
    link_target_before: Regex,
    token: Regex,
}

impl SectionRefs {
    pub(crate) fn new() -> Self {
        let re = |p: &str| crate::static_regex(p);
        Self {
            inline_code: re("`[^`]*`"),
            link: re("\\[[^\\]]*\\]\\([^)]*\\)"),
            url_before: re("(?i)https?://[^\\s]*$"),
            link_target_before: re("\\]\\([^\\s]*$"),
            token: re("§\\s*[0-9.０-９]+"),
        }
    }

    fn inside_url(&self, before: &str) -> bool {
        let trimmed = before.trim_end();
        self.url_before.is_match(trimmed) || self.link_target_before.is_match(trimmed)
    }
}

/// JavaScript's `\s`.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

impl Rule for SectionRefs {
    fn name(&self) -> &'static str {
        "validate-section-refs"
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let doc = ctx.doc;
        let src = doc.src;
        let mut in_fence = false;
        let mut line_start = 0;
        for line in src.split('\n') {
            let this_start = line_start;
            line_start += line.len() + 1;
            if line.trim().starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence || !line.contains('§') {
                continue;
            }
            let prose = self.inline_code.replace_all(line, "");
            let prose = self.link.replace_all(&prose, "");
            for (pos, _) in prose.match_indices('§') {
                let before = &prose[..pos];
                if before.ends_with('\\') {
                    continue;
                }
                let rest = &prose[pos..];
                let next = rest['§'.len_utf8()..].chars().next();
                let wanted = next.is_some_and(|c| {
                    c.is_ascii_digit() || is_js_space(c) || ('０'..='９').contains(&c)
                });
                if !wanted || self.inside_url(before) {
                    continue;
                }
                let Some(token) = self.token.find(rest) else {
                    continue;
                };
                let number = token.as_str()['§'.len_utf8()..].trim_start_matches(is_js_space);
                // The column counts the line after the code and links are
                // cut out, like the predecessor; the byte offset only has to
                // land on the same line, so it is the line start plus the
                // column in characters.
                let column = prose[..pos].encode_utf16().count();
                let index = line_offset(line, this_start, column);
                out.push(Violation {
                    index,
                    message: format!(
                        "セクション参照に § 記号を使用しないでください。 → {number}参照 を使用してください"
                    ),
                    fix: None,
                });
            }
        }
    }
}

/// Byte offset in the source of the character at UTF-16 `column` of `line`
/// (clamped to the line), so that the column computed from it again equals
/// `column + 1`.
fn line_offset(line: &str, line_start: usize, column: usize) -> usize {
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= column {
            return line_start + i;
        }
        units += c.len_utf16();
    }
    line_start + line.len()
}
