//! Rewriting values into Typst literals and assembling `main.typ`.

use puzzle_theme::{FontFamilies, Rgb};
use std::fmt::Write as _;

use crate::PdfJob;

/// A Typst string literal. `\`, `"`, `\n`, `\r`, `\t` and the other control characters are
/// escaped; every other character (emoji included) is written as is.
pub(crate) fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A string, or `none` for a missing or empty value.
fn optional(s: Option<&str>) -> String {
    match s {
        Some(s) if !s.is_empty() => string(s),
        _ => "none".to_string(),
    }
}

/// An array literal. A single element needs the trailing comma, or Typst reads it as a
/// parenthesised value.
fn array(items: &[String]) -> String {
    match items {
        [] => "()".to_string(),
        [one] => {
            let mut out = String::with_capacity(one.len() + 3);
            out.push('(');
            out.push_str(one);
            out.push_str(",)");
            out
        }
        many => format!("({})", many.join(", ")),
    }
}

fn strings(items: &[String]) -> String {
    array(&items.iter().map(|s| string(s)).collect::<Vec<_>>())
}

fn colour(c: Rgb) -> String {
    format!("rgb(\"{c}\")")
}

/// The colours of every role as a dictionary. The accent colours and the confidentiality colour
/// are the document's (a profile may have replaced the palette's), the rest the palette's.
fn colors(i: &puzzle_theme::TemplateInputs) -> String {
    let parts: Vec<String> = i
        .colors
        .named()
        .iter()
        .map(|(name, value)| {
            let value = match *name {
                "accent" => i.accent,
                "accent2" => i.accent2,
                "confidential" => i.confidential_color,
                _ => *value,
            };
            format!("{name}: {}", colour(value))
        })
        .collect();
    format!("({})", parts.join(", "))
}

fn fonts(f: &FontFamilies) -> String {
    format!(
        "(body: {}, heading: {}, mono: {})",
        strings(&f.body),
        strings(&f.heading),
        strings(&f.mono)
    )
}

/// The styles of the components as a dictionary: `alert`, `table`, `quote` and `list` by name,
/// `heading` and `caption` with their options, and `code` (with the numbering and the label, and
/// the colours of the dark style when that is the style).
fn components(i: &puzzle_theme::TemplateInputs) -> String {
    let c = &i.components;
    let mut code = format!(
        "style: \"{}\", line-numbers: {}, language-label: {}",
        c.code.name(),
        c.line_numbers.pdf,
        c.language_label
    );
    if c.code == puzzle_theme::CodeStyle::Dark {
        let dark = i.colors.dark_code();
        let _ = write!(
            code,
            ", dark: (ground: {}, text: {}, faint: {}, rule: {})",
            colour(dark.ground),
            colour(dark.text),
            colour(dark.faint),
            colour(dark.rule)
        );
    }
    format!(
        "(alert: \"{}\", code: ({code}), table: \"{}\", heading: (style: \"{}\", chapter-break: {}), caption: (style: \"{}\", position: \"{}\"), quote: \"{}\", list: \"{}\")",
        c.alert.name(),
        c.table.name(),
        c.heading.name(),
        c.chapter_break,
        c.caption.name(),
        c.caption_position.name(),
        c.quote.name(),
        c.list.name()
    )
}

/// The text of `main.typ`: the template call with the document's values, a blank line, and
/// the body.
pub(crate) fn compose(job: &PdfJob) -> String {
    let i = job.inputs;
    let revisions: Vec<String> = i
        .revisions
        .iter()
        .map(|r| {
            format!(
                "({}, {}, {}, {})",
                string(&r.version),
                string(&r.date),
                string(&r.note),
                optional(r.author.as_deref())
            )
        })
        .collect();
    let logo = i
        .logo
        .as_deref()
        .filter(|l| !l.is_empty())
        .map(|l| format!("/workspace/{}", l.trim_start_matches('/')));
    let fields: [(&str, String); 25] = [
        ("title", string(&i.title)),
        ("doc-id", optional(i.doc_id.as_deref())),
        ("version", optional(i.version.as_deref())),
        ("date", optional(i.date.as_deref())),
        ("author", optional(i.author.as_deref())),
        ("company", optional(i.company.as_deref())),
        ("department", optional(i.department.as_deref())),
        (
            "copyright-year",
            i.copyright_year
                .map_or_else(|| "none".to_string(), |y| y.to_string()),
        ),
        ("logo", optional(logo.as_deref())),
        ("confidential", optional(i.confidential.as_deref())),
        ("confidential-color", colour(i.confidential_color)),
        ("watermark", optional(i.watermark.as_deref())),
        ("cover-theme", string(&i.cover_theme)),
        (
            "cover-ratio",
            format!("({}, {})", i.cover_ratio.0, i.cover_ratio.1),
        ),
        ("cover-seed", i.cover_seed.to_string()),
        ("stamps", strings(&i.stamps)),
        ("accent", colour(i.accent)),
        ("accent2", colour(i.accent2)),
        ("revisions", array(&revisions)),
        ("features", strings(&i.features)),
        ("colors", colors(i)),
        ("toc-depth", i.toc_depth.to_string()),
        ("number-depth", i.number_depth.to_string()),
        ("fonts", fonts(&i.fonts)),
        ("components", components(i)),
    ];
    let mut out = String::from(
        "#import \"/theme/typst/template.typ\": template, alert, table-block\n#show: template.with(\n",
    );
    for (key, value) in fields {
        let _ = writeln!(out, "  {key}: {value},");
    }
    out.push_str(")\n\n");
    out.push_str(job.body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped() {
        assert_eq!(string("plain"), "\"plain\"");
        assert_eq!(string("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(string("l1\nl2\r\tz"), r#""l1\nl2\r\tz""#);
        assert_eq!(string("\u{1}\u{1f}\u{7f}"), r#""\u{1}\u{1f}\u{7f}""#);
        // Nothing else is special inside a Typst string.
        assert_eq!(string("# $ @ < 😀 日本"), "\"# $ @ < 😀 日本\"");
    }

    #[test]
    fn optional_strings() {
        assert_eq!(optional(None), "none");
        assert_eq!(optional(Some("")), "none");
        assert_eq!(optional(Some("x")), "\"x\"");
    }

    #[test]
    fn arrays_keep_the_trailing_comma_of_one_element() {
        assert_eq!(strings(&[]), "()");
        assert_eq!(strings(&["a".into()]), "(\"a\",)");
        assert_eq!(strings(&["a".into(), "b".into()]), "(\"a\", \"b\")");
        assert_eq!(array(&["(\"1\", \"2\")".into()]), "((\"1\", \"2\"),)");
    }

    #[test]
    fn colours_are_lower_case_hex() {
        assert_eq!(colour(Rgb(0x2b, 0x57, 0x97)), "rgb(\"#2b5797\")");
    }

    #[test]
    fn compose_of_an_empty_input_uses_none_and_empty_arrays() {
        use puzzle_theme::{Roots, TemplateInputs};
        use std::path::Path;

        let theme = puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        let fonts = crate::FontSet::load_isolated(&theme, &[], &[]).unwrap();
        let mut inputs = TemplateInputs::from_theme(&theme, "");
        inputs.author = Some(String::new());
        inputs.logo = Some(String::new());
        let p = Path::new(".");
        let job = PdfJob {
            body: "= X\n",
            inputs: &inputs,
            theme: &theme,
            fonts: &fonts,
            roots: Roots {
                target: p,
                generated: p,
                workspace: p,
            },
            standard: None,
            timestamp: None,
        };
        let main = compose(&job);
        let expected = r##"#import "/theme/typst/template.typ": template, alert, table-block
#show: template.with(
  title: "",
  doc-id: none,
  version: none,
  date: none,
  author: none,
  company: none,
  department: none,
  copyright-year: none,
  logo: none,
  confidential: none,
  confidential-color: rgb("#c8102e"),
  watermark: none,
  cover-theme: "mosaic",
  cover-ratio: (7, 3),
  cover-seed: 0,
  stamps: (),
  accent: rgb("#2b5797"),
  accent2: rgb("#3aa0c8"),
  revisions: (),
  features: (),
  colors: (ink: rgb("#16181d"), mute: rgb("#5f6570"), faint: rgb("#a4a9b1"), accent: rgb("#2b5797"), accent2: rgb("#3aa0c8"), confidential: rgb("#c8102e"), rule: rgb("#c9cdd3"), surface: rgb("#eceef1"), code: rgb("#f5f6f6"), tint: rgb("#e9eff7"), watermark: rgb("#c4c9d0"), alert-note: rgb("#2b5797"), alert-tip: rgb("#1b7a55"), alert-important: rgb("#5b4bb5"), alert-warning: rgb("#a86a00"), alert-caution: rgb("#c8102e")),
  toc-depth: 3,
  number-depth: 4,
  fonts: (body: ("Inter", "Noto Sans CJK JP"), heading: ("Inter", "Noto Sans CJK JP"), mono: ("Intel One Mono", "Noto Sans Mono CJK JP")),
  components: (alert: "bar", code: (style: "box", line-numbers: true, language-label: false), table: "rule", heading: (style: "rule", chapter-break: true), caption: (style: "label", position: "below"), quote: "native", list: "native"),
)

= X
"##;
        assert_eq!(main, expected);
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Reads a Typst string literal back. Returns `None` when `literal` is not one: a missing
    /// quote, a raw `"`, a raw control character, or an escape Typst does not define.
    fn unquote(literal: &str) -> Option<String> {
        let inner = literal.strip_prefix('"')?.strip_suffix('"')?;
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                if c == '"' || (c as u32) < 0x20 || c == '\u{7f}' {
                    return None;
                }
                out.push(c);
                continue;
            }
            match chars.next()? {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    if chars.next()? != '{' {
                        return None;
                    }
                    let mut code = 0u32;
                    let mut digits = 0;
                    loop {
                        let d = chars.next()?;
                        if d == '}' {
                            break;
                        }
                        code = code * 16 + d.to_digit(16)?;
                        digits += 1;
                        if digits > 6 {
                            return None;
                        }
                    }
                    if digits == 0 {
                        return None;
                    }
                    out.push(char::from_u32(code)?);
                }
                _ => return None,
            }
        }
        Some(out)
    }

    // Kani cannot unroll a string of symbolic length or a symbolic non-concrete `char` in
    // reasonable time (a single symbolic character did not finish in 100 s), so these
    // harnesses enumerate concrete characters, one of each kind `string` treats differently. Each call is a full symbolic-execution proof for its input.

    /// `string` of the one-character text `code` is a valid Typst string literal that reads
    /// back as the text, and no control character, quote or backslash stays raw in it.
    fn check_char(code: u32) {
        let c = char::from_u32(code).unwrap();
        let mut s = String::new();
        s.push(c);
        let literal = string(&s);
        assert!(unquote(&literal).as_deref() == Some(s.as_str()));
        // The bytes between the quotes hold no `"` that is not escaped, no raw control byte.
        let inner = &literal.as_bytes()[1..literal.len() - 1];
        let mut escaped = false;
        for &b in inner {
            assert!(escaped || b != b'"');
            assert!(b >= 0x20 && b != 0x7f);
            escaped = !escaped && b == b'\\';
        }
        assert!(!escaped);
    }

    /// A letter, a quote and a backslash.
    #[kani::proof]
    #[kani::unwind(12)]
    fn string_literal_round_trips_for_letters_quotes_and_backslashes() {
        check_char(0x61);
        check_char(0x22);
        check_char(0x5c);
    }

    /// Line break, carriage return and tab have their own escapes.
    #[kani::proof]
    #[kani::unwind(12)]
    fn string_literal_round_trips_for_named_escapes() {
        check_char(0x0a);
        check_char(0x0d);
        check_char(0x09);
    }

    /// An accented letter, a CJK character and an emoji pass through as they are.
    #[kani::proof]
    #[kani::unwind(12)]
    fn string_literal_round_trips_for_non_ascii_characters() {
        check_char(0xe9);
        check_char(0x65e5);
        check_char(0x1f600);
    }

    /// A one-element array carries the trailing comma Typst needs to tell it from a
    /// parenthesised value; an empty one is `()`.
    #[kani::proof]
    #[kani::unwind(10)]
    fn array_of_one_has_the_trailing_comma() {
        let one = [String::from("\"x\"")];
        assert!(array(&[]) == "()");
        assert!(array(&one) == "(\"x\",)");
    }

    /// A missing or empty value is `none`; any other value is a string literal.
    #[kani::proof]
    #[kani::unwind(6)]
    fn optional_is_none_exactly_for_missing_or_empty() {
        assert!(optional(None) == "none");
        assert!(optional(Some("")) == "none");
        assert!(optional(Some("a")) == "\"a\"");
        assert!(optional(Some("\"")) == "\"\\\"\"");
    }

    #[test]
    fn a_revision_is_a_quadruple_with_none_for_a_missing_author() {
        use puzzle_theme::{Revision, Roots, TemplateInputs};
        use std::path::Path;

        let theme = puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        let fonts = crate::FontSet::load_isolated(&theme, &[], &[]).unwrap();
        let mut inputs = TemplateInputs::from_theme(&theme, "");
        let revision = |version: &str, author: Option<&str>| Revision {
            version: version.into(),
            date: "2026-12-06".into(),
            note: "n".into(),
            author: author.map(Into::into),
        };
        inputs.revisions = vec![revision("1", Some("A")), revision("2", None)];
        let p = Path::new(".");
        let job = PdfJob {
            body: "",
            inputs: &inputs,
            theme: &theme,
            fonts: &fonts,
            roots: Roots {
                target: p,
                generated: p,
                workspace: p,
            },
            standard: None,
            timestamp: None,
        };
        let main = compose(&job);
        assert!(
            main.contains(
                "revisions: ((\"1\", \"2026-12-06\", \"n\", \"A\"), (\"2\", \"2026-12-06\", \"n\", none)),"
            ),
            "{main}"
        );
    }
}
