// Ported from sotola122/Tessaline src/renderer-escape.ts and src/svg-xml.ts
// (MIT, Copyright sotola122)
//
//! Escaping and token helpers of the renderers.

use std::sync::LazyLock;

use regex::Regex;

use crate::value::js_trim;

/// `escapeHtml`: `& < > " '`.
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// `escapeAttribute`.
pub fn escape_attribute(value: &str) -> String {
    escape_html(value)
}

/// `escapeWithBreaks`: escaped, each line break a `<br />`.
pub fn escape_with_breaks(value: &str) -> String {
    escape_html(value)
        .replace("\r\n", "<br />")
        .replace('\n', "<br />")
}

static STYLE_END: LazyLock<Regex> = LazyLock::new(|| puzzle_dsl_core::static_regex(r"(?i)</style"));

/// `escapeInlineStyle`: no `</style` can end the element early.
pub fn escape_inline_style(value: &str) -> String {
    STYLE_END.replace_all(value, "<\\/style").into_owned()
}

/// `fallbackText`: the text, or an em dash when it is missing or blank.
pub fn fallback_text(value: Option<&str>) -> String {
    match value {
        Some(text) if !js_trim(text).is_empty() => text.to_owned(),
        _ => "—".to_owned(),
    }
}

/// Lower-cased ASCII alphanumeric runs of `value`, joined by `-`.
fn dashed_token(value: &str) -> String {
    let lowered = js_trim(value).to_lowercase();
    lowered
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// `toAnchorId`: `if-op-<token>`.
pub fn to_anchor_id(value: &str) -> String {
    let token = dashed_token(value);
    format!("if-op-{}", if token.is_empty() { "item" } else { &token })
}

/// `toClassToken`.
pub fn to_class_token(value: &str) -> String {
    let token = dashed_token(value);
    if token.is_empty() {
        "generic".to_owned()
    } else {
        token
    }
}

/// `toDepth`: the nesting depth clamped to 0..=6.
pub fn to_depth(value: u32) -> u32 {
    value.min(6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escaping_includes_the_apostrophe() {
        assert_eq!(escape_html("a&b<c>\"d'"), "a&amp;b&lt;c&gt;&quot;d&#39;");
        assert_eq!(escape_with_breaks("a\r\nb\nc"), "a<br />b<br />c");
        assert_eq!(escape_inline_style("a</STYLE>b"), "a<\\/style>b");
    }

    #[test]
    fn tokens_are_dashed_ascii() {
        assert_eq!(to_anchor_id("ble.env.service"), "if-op-ble-env-service");
        assert_eq!(to_anchor_id("  Get Item!! "), "if-op-get-item");
        assert_eq!(to_anchor_id("日本語"), "if-op-item");
        assert_eq!(
            to_class_token("Request (inbound) - application/json"),
            "request-inbound-application-json"
        );
        assert_eq!(to_class_token("日本語"), "generic");
        assert_eq!(to_depth(9), 6);
    }

    #[test]
    fn blank_text_falls_back_to_a_dash() {
        assert_eq!(fallback_text(None), "—");
        assert_eq!(fallback_text(Some("  ")), "—");
        assert_eq!(fallback_text(Some("x")), "x");
    }
}
