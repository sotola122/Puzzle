//! JavaScript regular expressions, as dictionaries and rule options write
//! them, compiled with `fancy-regex`.
//!
//! The translation is small: it makes `\d`, `\w` and `\b` ASCII-only like
//! JavaScript's, and rewrites the two forms `[^]` and `[]`. Everything else
//! is passed through, so syntax `fancy-regex` does not know is an error.

use fancy_regex::Regex;

/// Compiles `source` with the `m` flag and optionally `i`.
pub(crate) fn compile(source: &str, ignore_case: bool) -> Result<Regex, String> {
    let translated = translate(source);
    let flags = if ignore_case { "(?mi)" } else { "(?m)" };
    Regex::new(&format!("{flags}{translated}")).map_err(|e| format!("{source}: {e}"))
}

/// A pattern of `@textlint/regexp-string-matcher`: `/source/flags` is a
/// regular expression, anything else is literal text.
pub(crate) fn pattern_regex(pattern: &str) -> Result<Regex, String> {
    if pattern.is_empty() {
        return Err("Empty string can not handled".into());
    }
    match parse_literal(pattern, "guimysd") {
        Some((source, flags)) => compile(&source, flags.contains('i')),
        None => Regex::new(&fancy_regex::escape(pattern)).map_err(|e| e.to_string()),
    }
}

/// The byte ranges `regexes` match in `text`.
pub(crate) fn match_ranges(text: &str, regexes: &[Regex]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for re in regexes {
        for m in re.find_iter(text).flatten() {
            out.push((m.start(), m.end()));
        }
    }
    out
}

/// Splits `/source/flags` into its parts. Accepts the flags JavaScript has.
pub(crate) fn parse_literal(text: &str, flag_chars: &str) -> Option<(String, String)> {
    let rest = text.strip_prefix('/')?;
    let close = rest.rfind('/')?;
    let (source, flags) = (&rest[..close], &rest[close + 1..]);
    (!source.is_empty() && flags.chars().all(|c| flag_chars.contains(c)))
        .then(|| (source.to_string(), flags.to_string()))
}

// `\b` and `\B` with ASCII word characters, as lookarounds: the regex engine
// has no ASCII-only boundary.
const WORD_BOUNDARY: &str =
    "(?:(?<=[A-Za-z0-9_])(?![A-Za-z0-9_])|(?<![A-Za-z0-9_])(?=[A-Za-z0-9_]))";
const NOT_WORD_BOUNDARY: &str =
    "(?:(?<=[A-Za-z0-9_])(?=[A-Za-z0-9_])|(?<![A-Za-z0-9_])(?![A-Za-z0-9_]))";

fn translate(source: &str) -> String {
    let mut out = String::with_capacity(source.len() + 8);
    let mut chars = source.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('d') => out.push_str(if in_class { "0-9" } else { "[0-9]" }),
                Some('w') => out.push_str(if in_class {
                    "A-Za-z0-9_"
                } else {
                    "[A-Za-z0-9_]"
                }),
                Some('b') if !in_class => out.push_str(WORD_BOUNDARY),
                Some('B') if !in_class => out.push_str(NOT_WORD_BOUNDARY),
                Some('/') => out.push('/'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push_str("\\\\"),
            },
            '[' if !in_class => {
                if chars.peek() == Some(&'^') {
                    let mut ahead = chars.clone();
                    ahead.next();
                    if ahead.peek() == Some(&']') {
                        chars.next();
                        chars.next();
                        out.push_str("(?s:.)");
                        continue;
                    }
                } else if chars.peek() == Some(&']') {
                    chars.next();
                    out.push_str("(?!)");
                    continue;
                }
                in_class = true;
                out.push('[');
                if chars.peek() == Some(&'^') {
                    out.push('^');
                    chars.next();
                }
            }
            '[' => out.push_str("\\["),
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_boundary_is_ascii() {
        let re = compile("\\bab\\b", false).unwrap();
        assert!(re.is_match("あab う").unwrap());
        assert!(!re.is_match("xab").unwrap());
    }

    #[test]
    fn digit_class_is_ascii() {
        let re = compile("^\\d+$", false).unwrap();
        assert!(re.is_match("123").unwrap());
        assert!(!re.is_match("１２３").unwrap());
    }

    #[test]
    fn lookbehind_and_multiline() {
        let re = compile("(?<!記)事$", false).unwrap();
        assert!(re.is_match("記事\n大事\n").unwrap());
        let m = re.find("記事\n大事\n").unwrap().unwrap();
        assert_eq!(m.start(), "記事\n大".len());
    }

    #[test]
    fn literal_forms() {
        assert_eq!(
            parse_literal("/a\\/b/i", "gimy"),
            Some(("a\\/b".into(), "i".into()))
        );
        assert_eq!(parse_literal("plain", "gimy"), None);
        assert_eq!(parse_literal("/a/x", "gimy"), None);
    }

    #[test]
    fn any_char_class() {
        let re = compile("a[^]b", false).unwrap();
        assert!(re.is_match("a\nb").unwrap());
    }
}
