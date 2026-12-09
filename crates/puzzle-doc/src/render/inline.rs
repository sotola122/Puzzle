//! Transforms 7 and 0 on inlines: HTML tags, links to headings, East Asian line breaks.

use std::sync::LazyLock;

use puzzle_diag::codes;
use regex::Regex;
use weavon_ast::{Attr, Inline};

use super::{Ctx, classes};
use crate::document::Format;
use crate::emit::raw_inline;

/// Tags that become markup. `br` is the only one that has no closing tag.
const PAIRED: &[&str] = &[
    "b", "strong", "i", "em", "u", "s", "mark", "sub", "sup", "span",
];

static TAG: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r"^<(/?)([A-Za-z][A-Za-z0-9-]*)([^>]*)>$"));
static STYLE: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r#"(?i)\bstyle\s*=\s*(?:"([^"]*)"|'([^']*)')"#));
static COLOR: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r"^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$"));

struct Tag {
    closing: bool,
    name: String,
    attrs: String,
}

fn parse_tag(raw: &str) -> Option<Tag> {
    let c = TAG.captures(raw.trim())?;
    Some(Tag {
        closing: !c[1].is_empty(),
        name: c[2].to_ascii_lowercase(),
        attrs: c[3].to_string(),
    })
}

/// The declarations a `<span style>` may carry.
#[derive(Debug, Default, PartialEq)]
struct SpanStyle {
    color: Option<String>,
    underline: bool,
    line_through: bool,
    overline: bool,
}

/// `None` when there is no `style`, or it has a declaration other than `color` (in hex)
/// and `text-decoration` (`underline`, `overline`, `line-through`), or it declares nothing.
fn parse_style(attrs: &str) -> Option<SpanStyle> {
    let c = STYLE.captures(attrs)?;
    let value = c.get(1).or(c.get(2))?.as_str();
    let mut style = SpanStyle::default();
    for declaration in value.split(';').map(str::trim).filter(|d| !d.is_empty()) {
        let (key, val) = declaration.split_once(':')?;
        let val = val.trim().to_ascii_lowercase();
        match key.trim().to_ascii_lowercase().as_str() {
            "color" => {
                if !COLOR.is_match(&val) {
                    return None;
                }
                style.color = Some(val);
            }
            "text-decoration" | "text-decoration-line" => {
                for word in val.split_whitespace() {
                    match word {
                        "underline" => style.underline = true,
                        "line-through" => style.line_through = true,
                        "overline" => style.overline = true,
                        _ => return None,
                    }
                }
            }
            _ => return None,
        }
    }
    (style != SpanStyle::default()).then_some(style)
}

/// East Asian characters, by the ranges weavon-typst uses.
fn east_asian(c: char) -> bool {
    matches!(c,
        '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// The last (`last`) or first character of what an inline shows; `None` for inlines
/// without characters (images, notes, raw).
fn edge_char(i: &Inline, last: bool) -> Option<char> {
    let pick =
        |v: &[Inline]| if last { v.last() } else { v.first() }.and_then(|i| edge_char(i, last));
    let of_str = |s: &str| {
        if last {
            s.chars().next_back()
        } else {
            s.chars().next()
        }
    };
    match i {
        Inline::Str(s) => of_str(s),
        Inline::Code(b) => of_str(&b.1),
        Inline::Emph(x)
        | Inline::Strong(x)
        | Inline::Underline(x)
        | Inline::Strikeout(x)
        | Inline::Superscript(x)
        | Inline::Subscript(x)
        | Inline::SmallCaps(x)
        | Inline::Quoted(_, x) => pick(x),
        Inline::Span(b) => pick(&b.1),
        Inline::Link(b) => pick(&b.1),
        _ => None,
    }
}

/// Transform 0: drops a soft break between two East Asian characters, so that the
/// line break does not become a space.
fn remove_east_asian_breaks(v: Vec<Inline>) -> Vec<Inline> {
    let keep: Vec<bool> = v
        .iter()
        .enumerate()
        .map(|(k, i)| {
            if !matches!(i, Inline::SoftBreak) || k == 0 {
                return true;
            }
            let before = edge_char(&v[k - 1], true);
            let after = v.get(k + 1).and_then(|n| edge_char(n, false));
            !matches!((before, after), (Some(a), Some(b)) if east_asian(a) && east_asian(b))
        })
        .collect();
    v.into_iter()
        .zip(keep)
        .filter_map(|(i, keep)| keep.then_some(i))
        .collect()
}

impl Ctx<'_> {
    /// Transforms one list of inlines, and the lists inside it.
    pub(super) fn inlines(&mut self, v: Vec<Inline>) -> Vec<Inline> {
        let v: Vec<Inline> = v.into_iter().map(|i| self.inline_children(i)).collect();
        self.convert(&v)
    }

    fn convert(&mut self, v: &[Inline]) -> Vec<Inline> {
        let v = self.html_tags(v);
        remove_east_asian_breaks(v)
    }

    fn inline_children(&mut self, i: Inline) -> Inline {
        match i {
            Inline::Emph(x) => Inline::Emph(self.inlines(x)),
            Inline::Strong(x) => Inline::Strong(self.inlines(x)),
            Inline::Underline(x) => Inline::Underline(self.inlines(x)),
            Inline::Strikeout(x) => Inline::Strikeout(self.inlines(x)),
            Inline::Superscript(x) => Inline::Superscript(self.inlines(x)),
            Inline::Subscript(x) => Inline::Subscript(self.inlines(x)),
            Inline::SmallCaps(x) => Inline::SmallCaps(self.inlines(x)),
            Inline::Quoted(q, x) => Inline::Quoted(q, self.inlines(x)),
            Inline::Span(b) => {
                let (attr, x) = *b;
                Inline::span(attr, self.inlines(x))
            }
            Inline::Link(b) => {
                let (attr, x, target) = *b;
                let x = self.inlines(x);
                if let Some(id) = target.url.strip_prefix('#')
                    && !id.is_empty()
                    && !self.ids.contains(id)
                {
                    self.report(
                        codes::W_DOC_LINK_UNRESOLVED,
                        format!("link target #{id} does not exist; written as text"),
                        Some(&format!("](#{id}")),
                    );
                    return Inline::span(Attr::default(), x);
                }
                Inline::link(attr, x, target)
            }
            Inline::Note(bs) => Inline::Note(self.blocks(bs, false)),
            other => other,
        }
    }

    /// Replaces `RawInline(html)` by markup, or by its text with a warning.
    fn html_tags(&mut self, v: &[Inline]) -> Vec<Inline> {
        let mut out = Vec::with_capacity(v.len());
        let mut i = 0;
        while i < v.len() {
            let Inline::RawInline(raw) = &v[i] else {
                out.push(v[i].clone());
                i += 1;
                continue;
            };
            if raw.0.0 != "html" {
                out.push(v[i].clone());
                i += 1;
                continue;
            }
            let text = raw.1.as_str();
            if text.starts_with("<!--") {
                i += 1;
                continue;
            }
            let tag = parse_tag(text);
            if let Some(t) = &tag
                && !t.closing
            {
                if t.name == "br" {
                    out.push(Inline::LineBreak);
                    i += 1;
                    continue;
                }
                if PAIRED.contains(&t.name.as_str())
                    && let Some(close) = find_close(v, i, &t.name)
                {
                    let style = if t.name == "span" {
                        parse_style(&t.attrs)
                    } else {
                        None
                    };
                    if t.name != "span" || style.is_some() {
                        let inner = self.convert(&v[i + 1..close]);
                        out.push(self.wrap(&t.name, style, inner));
                        i = close + 1;
                        continue;
                    }
                }
            }
            let shown = match &tag {
                Some(t) if t.closing => format!("</{}>", t.name),
                Some(t) => format!("<{}>", t.name),
                None => text.to_string(),
            };
            self.report(
                codes::W_DOC_HTML_TAG_LITERAL,
                format!("unsupported inline HTML tag {shown}; written as text"),
                Some(text),
            );
            out.push(Inline::Str(text.into()));
            i += 1;
        }
        out
    }

    fn wrap(&self, name: &str, style: Option<SpanStyle>, inner: Vec<Inline>) -> Inline {
        match name {
            "b" | "strong" => Inline::Strong(inner),
            "i" | "em" => Inline::Emph(inner),
            "u" => Inline::Underline(inner),
            "s" => Inline::Strikeout(inner),
            "sub" => Inline::Subscript(inner),
            "sup" => Inline::Superscript(inner),
            "mark" => Inline::span(classes(&["mark"]), inner),
            _ => self.styled_span(style.unwrap_or_default(), inner),
        }
    }

    fn styled_span(&self, style: SpanStyle, inner: Vec<Inline>) -> Inline {
        let mut cur = inner;
        if style.underline {
            cur = vec![Inline::Underline(cur)];
        }
        if style.line_through {
            cur = vec![Inline::Strikeout(cur)];
        }
        if style.overline {
            cur = match self.fmt {
                Format::Typst => {
                    let mut v = vec![raw_inline(Format::Typst, "#overline[")];
                    v.extend(cur);
                    v.push(raw_inline(Format::Typst, "]"));
                    v
                }
                Format::Html => vec![Inline::span(
                    Attr::new(
                        "",
                        vec![],
                        vec![("style".into(), "text-decoration: overline".into())],
                    ),
                    cur,
                )],
            };
        }
        if let Some(color) = style.color {
            let attribute = match self.fmt {
                Format::Typst => ("typst:text:fill".into(), format!("rgb(\"{color}\")").into()),
                Format::Html => ("style".into(), format!("color: {color}").into()),
            };
            cur = vec![Inline::span(Attr::new("", vec![], vec![attribute]), cur)];
        }
        if cur.len() == 1 {
            cur.remove(0)
        } else {
            Inline::span(Attr::default(), cur)
        }
    }
}

/// The index of the closing tag of the `<name>` at `open`, counting nested tags of the
/// same name.
fn find_close(v: &[Inline], open: usize, name: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (j, i) in v.iter().enumerate().skip(open + 1) {
        let Inline::RawInline(raw) = i else { continue };
        let Some(t) = parse_tag(&raw.1) else { continue };
        if t.name != name {
            continue;
        }
        if !t.closing {
            depth += 1;
        } else if depth == 0 {
            return Some(j);
        } else {
            depth -= 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles() {
        let s =
            parse_style(" style=\"text-decoration: underline line-through; COLOR:#0A0\"").unwrap();
        assert_eq!(
            s,
            SpanStyle {
                color: Some("#0a0".into()),
                underline: true,
                line_through: true,
                overline: false
            }
        );
        assert!(
            parse_style(" style='text-decoration: overline;'")
                .unwrap()
                .overline
        );
        assert!(parse_style(" style=\"color: red\"").is_none());
        assert!(parse_style(" style=\"color: #12\"").is_none());
        assert!(parse_style(" style=\"font-weight: bold\"").is_none());
        assert!(parse_style(" style=\"color:#123456; margin: 0\"").is_none());
        assert!(parse_style(" style=\"\"").is_none());
        assert!(parse_style(" class=\"x\"").is_none());
        assert!(parse_style(" style=\"text-decoration: blink\"").is_none());
        assert!(parse_style(" style=\"color:#12345678\"").is_some());
    }

    #[test]
    fn tags() {
        let t = parse_tag("</Span >").unwrap();
        assert!(t.closing);
        assert_eq!(t.name, "span");
        let t = parse_tag("<br/>").unwrap();
        assert_eq!((t.closing, t.name.as_str()), (false, "br"));
        assert!(parse_tag("<!-- x -->").is_none());
        assert!(parse_tag("<a href=\"x\">").is_some());
    }

    fn s(t: &str) -> Inline {
        Inline::Str(t.into())
    }

    #[test]
    fn east_asian_breaks() {
        let v = vec![s("日本語"), Inline::SoftBreak, s("続き")];
        assert_eq!(remove_east_asian_breaks(v), vec![s("日本語"), s("続き")]);
        // Japanese and a Latin word: a space stays
        let v = vec![s("日本語"), Inline::SoftBreak, s("English")];
        assert_eq!(remove_east_asian_breaks(v.clone()), v);
        let v = vec![s("English"), Inline::SoftBreak, s("日本語")];
        assert_eq!(remove_east_asian_breaks(v.clone()), v);
        // through emphasis and code
        let v = vec![
            Inline::Strong(vec![s("太字")]),
            Inline::SoftBreak,
            Inline::Code(Box::new((Attr::default(), "コード".into()))),
        ];
        assert_eq!(remove_east_asian_breaks(v).len(), 2);
        // nothing to see on the other side
        let v = vec![s("日本語"), Inline::SoftBreak, Inline::Note(vec![])];
        assert_eq!(remove_east_asian_breaks(v.clone()), v);
        let v = vec![Inline::SoftBreak, s("日本語")];
        assert_eq!(remove_east_asian_breaks(v.clone()), v);
    }

    #[test]
    fn close_tag_search_counts_nesting() {
        let raw = |t: &str| raw_inline(Format::Html, t);
        let v = vec![
            raw("<b>"),
            s("a"),
            raw("<b>"),
            s("b"),
            raw("</b>"),
            raw("</b>"),
            raw("</b>"),
        ];
        assert_eq!(find_close(&v, 0, "b"), Some(5));
        assert_eq!(find_close(&v, 2, "b"), Some(4));
        assert_eq!(find_close(&v, 0, "i"), None);
    }
}
