//! XML escaping, SVG ids, CSS font stacks and the size of an SVG root.

/// Escapes `& < > "`: the four characters Wireglyph, Tessaline and most of
/// beautiful-mermaid replace.
pub fn escape_xml(text: &str) -> String {
    escape(text, false)
}

/// Like [`escape_xml`], and `'` becomes `&#39;`: beautiful-mermaid's
/// `multiline-utils.escapeXml`.
pub fn escape_xml_apos(text: &str) -> String {
    escape(text, true)
}

fn escape(text: &str, apostrophe: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' if apostrophe => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Wireglyph's `svgId`: the prefix with everything outside `[A-Za-z0-9_-]`
/// removed, followed by the suffix. An empty prefix leaves the suffix as is.
pub fn svg_id(prefix: &str, suffix: &str) -> String {
    let mut id: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    id.push_str(suffix);
    id
}

/// A CSS `font-family` value: each name single-quoted, joined with `,`, then
/// `generic`. Characters that could end the value or the attribute (`' " \ ; { } < >`
/// and control characters) are dropped from names; empty names are skipped.
pub fn css_font_stack(families: &[String], generic: &str) -> String {
    let mut parts: Vec<String> = families
        .iter()
        .map(|name| {
            name.chars()
                .filter(|c| !c.is_control() && !"'\"\\;{}<>".contains(*c))
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .map(|name| format!("'{name}'"))
        .collect();
    parts.push(generic.to_owned());
    parts.join(",")
}

/// The natural size in CSS pixels of the `<svg>` root of `xml`: `width` and
/// `height` with their unit converted (`px`, none, `pt`, `pc`, `mm`, `cm`,
/// `in`), or the third and fourth number of `viewBox` for a missing or
/// relative (`%`, `em`) dimension. `None` when neither gives a positive size.
pub fn svg_root_size(xml: &str) -> Option<(f64, f64)> {
    let tag = root_tag(xml)?;
    let view_box = attribute(tag, "viewBox").and_then(|value| {
        let numbers: Vec<f64> = value
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|part| !part.is_empty())
            .map(str::parse::<f64>)
            .collect::<Result<_, _>>()
            .ok()?;
        (numbers.len() == 4).then(|| (numbers[2], numbers[3]))
    });
    let dimension = |name: &str, fallback: Option<f64>| {
        attribute(tag, name)
            .and_then(|value| length_to_px(&value))
            .or(fallback)
    };
    let width = dimension("width", view_box.map(|v| v.0))?;
    let height = dimension("height", view_box.map(|v| v.1))?;
    (width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite())
        .then_some((width, height))
}

fn length_to_px(value: &str) -> Option<f64> {
    let value = value.trim();
    let split = value
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .unwrap_or(value.len());
    // "1e" followed by a unit letter would be misread; units never start with e
    // except `em`/`ex`, which are relative and rejected below anyway.
    let (number, unit) = value.split_at(split);
    let number: f64 = number.parse().ok()?;
    let scale = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "mm" => 96.0 / 25.4,
        "cm" => 96.0 / 2.54,
        "in" => 96.0,
        _ => return None,
    };
    Some(number * scale)
}

/// The text of the first `<svg ...>` start tag.
fn root_tag(xml: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(offset) = xml[from..].find("<svg") {
        let start = from + offset;
        let after = xml[start + 4..].chars().next()?;
        if after.is_whitespace() || after == '>' || after == '/' {
            let mut quote = None;
            for (i, c) in xml[start..].char_indices() {
                match (quote, c) {
                    (None, '"' | '\'') => quote = Some(c),
                    (Some(q), c) if c == q => quote = None,
                    (None, '>') => return Some(&xml[start..=(start + i)]),
                    _ => {}
                }
            }
            return None;
        }
        from = start + 4;
    }
    None
}

/// The value of attribute `name` in a start tag (`name="v"` or `name='v'`).
fn attribute(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = tag.find(char::is_whitespace)?;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && !matches!(bytes[i], b'=' | b'>' | b'/')
            && !(bytes[i] as char).is_whitespace()
        {
            i += 1;
        }
        let key = &tag[key_start..i];
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            if key.is_empty() {
                i += 1;
            }
            continue;
        }
        i += 1;
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        let quote = *bytes.get(i)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let value_start = i + 1;
        let value_len = tag[value_start..].find(quote as char)?;
        let value = &tag[value_start..value_start + value_len];
        if key == name {
            return Some(value.to_owned());
        }
        i = value_start + value_len + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(
            escape_xml(r#"a&b<c>"d" 'e'"#),
            "a&amp;b&lt;c&gt;&quot;d&quot; 'e'"
        );
        assert_eq!(escape_xml_apos("it's"), "it&#39;s");
        assert_eq!(escape_xml("日本語"), "日本語");
    }

    #[test]
    fn svg_ids_drop_unsafe_prefix_characters_only() {
        assert_eq!(svg_id("g-", "packet"), "g-packet");
        assert_eq!(svg_id("", "a b"), "a b");
        assert_eq!(svg_id("f 1;<x>_y", "-id"), "f1x_y-id");
    }

    #[test]
    fn font_stack_sanitises_names() {
        let families = vec!["Inter".to_owned(), "Evil';}<x>".to_owned(), "  ".to_owned()];
        assert_eq!(
            css_font_stack(&families, "sans-serif"),
            "'Inter','Evilx',sans-serif"
        );
        assert_eq!(css_font_stack(&[], "monospace"), "monospace");
    }

    #[test]
    fn root_size_converts_units() {
        let svg = |attrs: &str| {
            format!("<svg xmlns=\"http://www.w3.org/2000/svg\" {attrs}><rect width=\"5\"/></svg>")
        };
        let cases = [
            (
                r#"width="160mm" height="145.6733mm""#,
                (160.0 * 96.0 / 25.4, 145.6733 * 96.0 / 25.4),
            ),
            (r#"width="100" height="50""#, (100.0, 50.0)),
            (r#"width="72pt" height="1in""#, (96.0, 96.0)),
            (r#"viewBox="0 0 794.9 560""#, (794.9, 560.0)),
            (
                r#"viewBox="0,0,10,20" width="100%" height="50%""#,
                (10.0, 20.0),
            ),
            (r#"viewBox="0 0 10 20" width="40" "#, (40.0, 20.0)),
        ];
        for (attrs, want) in cases {
            let (w, h) = svg_root_size(&svg(attrs)).expect(attrs);
            assert!(
                (w - want.0).abs() < 1e-9 && (h - want.1).abs() < 1e-9,
                "{attrs}: {w} {h}"
            );
        }
    }

    #[test]
    fn root_size_needs_a_positive_size() {
        assert_eq!(svg_root_size("<svg></svg>"), None);
        assert_eq!(svg_root_size(r#"<svg width="0" height="5"></svg>"#), None);
        assert_eq!(svg_root_size("not svg"), None);
        // `<svgx` is not the root; attribute values may contain `>`.
        assert_eq!(
            svg_root_size(
                r#"<svgx width="1" height="1"/><svg data-x="a>b" width="3" height="4"/>"#
            ),
            Some((3.0, 4.0))
        );
    }

    #[test]
    fn root_size_ignores_nested_attributes() {
        let xml = r#"<svg viewBox="0 0 10 10"><rect width="500" height="500"/></svg>"#;
        assert_eq!(svg_root_size(xml), Some((10.0, 10.0)));
    }
}
