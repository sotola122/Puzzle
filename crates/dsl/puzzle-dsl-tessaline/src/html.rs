// Ported from sotola122/Tessaline src/renderer.ts (MIT, Copyright sotola122)
//
//! The HTML fragment and the full HTML page.

use crate::escape::{escape_attribute, escape_html, escape_inline_style};
use crate::html_shared::{
    Chrome, build_operation_anchor_id, render_badge, render_chip, render_code, render_section,
    render_text_block, render_transport_chip,
};
use crate::html_tables::{operation_sections, render_overview_table};
use crate::model::{NormalizedExample, NormalizedOperation, NormalizedSpec};
use crate::options::RenderOptions;
use crate::tables::{overview_selected, select};
use crate::value::Value;

/// `renderSpecFragment`.
pub fn render_spec_fragment(spec: &NormalizedSpec, options: &RenderOptions) -> String {
    let chrome = options.chrome;
    let operations = filter_operations(&spec.operations, options);
    let selectors = options.tables.as_deref();

    let mut lines = vec!["<section class=\"if-spec\">".to_owned()];
    if chrome.is_full() {
        let info_text = |key: &str| spec.info.get(key).map_or_default(Value::js_string);
        lines.push("<header class=\"if-spec__header if-section\">".to_owned());
        lines.push(format!(
            "  <h2 class=\"if-spec__title\">{}</h2>",
            escape_html(&info_text("title"))
        ));
        lines.push(format!(
            "  <div class=\"if-spec__meta\">{} {}</div>",
            render_code(&info_text("id")),
            render_badge(&info_text("version"), Some("version"))
        ));
        let description = render_text_block(
            spec.info.get("description").and_then(Value::as_str),
            "if-spec__description",
        );
        if !description.is_empty() {
            lines.push(description);
        }
        lines.push("</header>".to_owned());
    }

    if overview_selected(selectors) {
        lines.push(if operations.is_empty() {
            render_section(
                "Operation Overview",
                "<p class=\"if-empty\">No operations matched the current filter.</p>",
                chrome,
            )
        } else {
            render_overview_table(&operations, &options.id_prefix, chrome)
        });
    }
    for operation in &operations {
        lines.push(render_operation_card(operation, options));
    }
    lines.push("</section>".to_owned());
    lines.join("\n")
}

/// The wrapper of [`render_spec_html`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HtmlDocument {
    pub inline_css: bool,
    pub css_text: Option<String>,
    /// The `<title>`; the spec's title when absent.
    pub title: Option<String>,
    /// The `lang` of `<html>`; `en` when absent.
    pub lang: Option<String>,
}

/// `renderSpecHtml`: the fragment in a complete page.
pub fn render_spec_html(
    spec: &NormalizedSpec,
    options: &RenderOptions,
    document: &HtmlDocument,
) -> String {
    let title = document
        .title
        .clone()
        .unwrap_or_else(|| spec.info.get("title").map_or_default(Value::js_string));
    let lang = document.lang.as_deref().unwrap_or("en");
    let style_tag = match document
        .css_text
        .as_deref()
        .filter(|c| document.inline_css && !c.is_empty())
    {
        Some(css) => format!("  <style>{}</style>", escape_inline_style(css)),
        None => String::new(),
    };
    [
        "<!DOCTYPE html>".to_owned(),
        format!("<html lang=\"{}\">", escape_attribute(lang)),
        "<head>".to_owned(),
        "  <meta charset=\"utf-8\" />".to_owned(),
        "  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />".to_owned(),
        format!("  <title>{}</title>", escape_html(&title)),
        style_tag,
        "</head>".to_owned(),
        "<body>".to_owned(),
        render_spec_fragment(spec, options),
        "</body>".to_owned(),
        "</html>".to_owned(),
    ]
    .into_iter()
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join("\n")
}

fn render_operation_card(operation: &NormalizedOperation, options: &RenderOptions) -> String {
    let chrome = options.chrome;
    let anchor = escape_attribute(&build_operation_anchor_id(
        &operation.id,
        &options.id_prefix,
    ));

    let mut sections = operation_sections(operation, chrome);
    let examples = render_examples(&operation.examples, chrome);
    if !examples.is_empty() {
        sections.push(("examples".to_owned(), examples));
    }

    let mut lines = vec![
        format!("<article class=\"if-operation\" id=\"{anchor}\">"),
        "  <header class=\"if-operation__header\">".to_owned(),
        format!(
            "    <div class=\"if-kicker\">{}</div>",
            render_operation_kicker(operation)
        ),
        format!(
            "    <h3 class=\"if-operation__title\">{}</h3>",
            escape_html(&operation.title)
        ),
        format!(
            "    <div class=\"if-subtle\">{}</div>",
            render_code(&operation.id)
        ),
        format!(
            "    {}",
            render_text_block(operation.summary.as_deref(), "if-operation__summary")
        ),
        format!(
            "    {}",
            render_text_block(
                operation.description.as_deref(),
                "if-operation__description"
            )
        ),
        "  </header>".to_owned(),
    ];
    lines.extend(select(sections, options.tables.as_deref()));
    lines.push("</article>".to_owned());
    lines.join("\n")
}

fn render_operation_kicker(operation: &NormalizedOperation) -> String {
    let mut parts = vec![
        render_transport_chip(&operation.transport),
        render_chip(&operation.interface_type, Some("interface")),
        render_chip(&operation.pattern, Some("pattern")),
    ];
    parts.extend(
        operation
            .tags
            .iter()
            .map(|tag| render_chip(tag, Some("tag"))),
    );
    parts.concat()
}

fn render_examples(examples: &[NormalizedExample], chrome: Chrome) -> String {
    if examples.is_empty() {
        return String::new();
    }
    let body = examples
        .iter()
        .map(|example| {
            let role = match example.role.as_deref().filter(|r| !r.is_empty()) {
                Some(role) => render_badge(role, Some("example-role")),
                None => String::new(),
            };
            [
                "<div class=\"if-example-card\">".to_owned(),
                format!(
                    "  <div class=\"if-example-card__header\"><strong>{}</strong>{role}</div>",
                    escape_html(&example.title)
                ),
                format!(
                    "  <pre class=\"if-example\"><code>{}</code></pre>",
                    escape_html(&example.value)
                ),
                "</div>".to_owned(),
            ]
            .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n");
    render_section(
        "Examples",
        &format!("<div class=\"if-example-grid\">{body}</div>"),
        chrome,
    )
}

fn filter_operations<'a>(
    operations: &'a [NormalizedOperation],
    options: &RenderOptions,
) -> Vec<&'a NormalizedOperation> {
    operations
        .iter()
        .filter(|operation| matches_operation(operation, options))
        .collect()
}

/// The renderer's own filter. It runs after the normaliser's and differs from
/// it: an empty `include_operations` keeps nothing, and `include.tags` must
/// all be present.
fn matches_operation(operation: &NormalizedOperation, options: &RenderOptions) -> bool {
    if let Some(ids) = &options.include_operations
        && !ids.contains(&operation.id)
    {
        return false;
    }
    let include = &options.include;
    let differs = |wanted: &Option<String>, actual: &str| {
        wanted
            .as_deref()
            .is_some_and(|w| !w.is_empty() && w != actual)
    };
    if differs(&include.transport, &operation.transport)
        || differs(&include.interface_type, &operation.interface_type)
        || differs(&include.pattern, &operation.pattern)
    {
        return false;
    }
    include
        .tags
        .as_ref()
        .is_none_or(|tags| tags.iter().all(|tag| operation.tags.contains(tag)))
}
