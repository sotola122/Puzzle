// Ported from sotola122/Tessaline src/renderer-shared.ts (MIT, Copyright sotola122)
//
//! Fragments shared by the HTML tables.

use crate::escape::{
    escape_attribute, escape_html, escape_with_breaks, to_anchor_id, to_class_token,
};
use crate::value::js_trim;

/// How much of the library's page furniture is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chrome {
    /// The library's output: the spec's title, id, version and description
    /// above the tables, and a heading and caption on every table.
    #[default]
    Full,
    /// Puzzle's output: the Markdown around the fence carries the headings, so
    /// the spec header, the table headings and the captions are left out.
    Bare,
}

impl Chrome {
    pub fn is_full(self) -> bool {
        self == Chrome::Full
    }
}

/// `buildOperationAnchorId`.
pub fn build_operation_anchor_id(operation_id: &str, id_prefix: &str) -> String {
    format!("{id_prefix}{}", to_anchor_id(operation_id))
}

/// `renderSection`. In [`Chrome::Bare`] the `<h4>` is left out.
pub fn render_section(title: &str, body: &str, chrome: Chrome) -> String {
    let mut lines = vec!["<section class=\"if-section\">".to_owned()];
    if chrome.is_full() {
        lines.push(format!(
            "  <h4 class=\"if-section__title\">{}</h4>",
            escape_html(title)
        ));
    }
    lines.push(body.to_owned());
    lines.push("</section>".to_owned());
    lines.join("\n")
}

/// `renderTextBlock`: empty for a missing or empty value.
pub fn render_text_block(value: Option<&str>, class_name: &str) -> String {
    match value {
        Some(text) if !text.is_empty() => format!(
            "<p class=\"{}\">{}</p>",
            escape_attribute(class_name),
            escape_with_breaks(text)
        ),
        _ => String::new(),
    }
}

/// `renderCode`.
pub fn render_code(value: &str) -> String {
    format!("<code class=\"if-code\">{}</code>", escape_html(value))
}

/// `renderChip`.
pub fn render_chip(label: &str, modifier: Option<&str>) -> String {
    render_pill("if-chip", label, modifier)
}

/// `renderBadge`.
pub fn render_badge(label: &str, modifier: Option<&str>) -> String {
    render_pill("if-badge", label, modifier)
}

/// `renderStatus`.
pub fn render_status(status: &str) -> String {
    format!(
        "<span class=\"if-status if-status--{}\">{}</span>",
        resolve_status_tone(status),
        escape_html(status)
    )
}

/// `renderOperationLink`.
pub fn render_operation_link(label: &str, operation_id: &str, id_prefix: &str) -> String {
    let anchor = escape_attribute(&build_operation_anchor_id(operation_id, id_prefix));
    format!(
        "<a class=\"if-link\" href=\"#{anchor}\">{}</a>",
        escape_html(label)
    )
}

/// `retryableLabel`: the tri-state of an error's `retryable`.
pub fn retryable_label(retryable: Option<bool>) -> &'static str {
    match retryable {
        Some(true) => "Retryable",
        Some(false) => "Non-retryable",
        None => "—",
    }
}

/// `renderRetryableBadge`.
pub fn render_retryable_badge(retryable: Option<bool>) -> String {
    let modifier = match retryable {
        Some(true) => "retryable-yes",
        Some(false) => "retryable-no",
        None => "retryable-unspecified",
    };
    render_badge(retryable_label(retryable), Some(modifier))
}

/// `renderTransportChip`.
pub fn render_transport_chip(transport: &str) -> String {
    render_chip(transport, Some(&to_class_token(transport)))
}

fn render_pill(base_class: &str, label: &str, modifier: Option<&str>) -> String {
    let classes = match modifier.filter(|m| !m.is_empty()) {
        Some(modifier) => format!("{base_class} {base_class}--{}", escape_attribute(modifier)),
        None => base_class.to_owned(),
    };
    format!("<span class=\"{classes}\">{}</span>", escape_html(label))
}

fn resolve_status_tone(status: &str) -> &'static str {
    let normalized = js_trim(status).to_lowercase();
    match normalized.chars().next() {
        Some('2') => "2xx",
        Some('3') => "3xx",
        Some('4') => "4xx",
        Some('5') => "5xx",
        _ => "default",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pills_and_status_tones() {
        assert_eq!(
            render_chip("ble-gatt", Some("ble-gatt")),
            "<span class=\"if-chip if-chip--ble-gatt\">ble-gatt</span>"
        );
        assert_eq!(render_badge("x", None), "<span class=\"if-badge\">x</span>");
        assert_eq!(
            render_status(" 404 "),
            "<span class=\"if-status if-status--4xx\"> 404 </span>"
        );
        assert_eq!(
            render_status("response"),
            "<span class=\"if-status if-status--default\">response</span>"
        );
    }

    #[test]
    fn retryable_is_a_tri_state() {
        assert!(render_retryable_badge(Some(true)).contains("if-badge--retryable-yes"));
        assert!(render_retryable_badge(Some(false)).contains("if-badge--retryable-no"));
        assert!(render_retryable_badge(None).contains("if-badge--retryable-unspecified"));
    }

    #[test]
    fn sections_drop_the_heading_in_bare_mode() {
        assert_eq!(
            render_section("T", "body", Chrome::Full),
            "<section class=\"if-section\">\n  <h4 class=\"if-section__title\">T</h4>\nbody\n</section>"
        );
        assert_eq!(
            render_section("T", "body", Chrome::Bare),
            "<section class=\"if-section\">\nbody\n</section>"
        );
    }
}
