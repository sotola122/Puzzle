// Ported from sotola122/Tessaline src/renderer-tables.ts (MIT, Copyright sotola122)
//
//! The HTML tables. Every function returns the `<section>` of one table, or an
//! empty string where the original draws nothing.

use crate::escape::{escape_attribute, escape_html, fallback_text, to_class_token, to_depth};
use crate::html_shared::{
    Chrome, render_badge, render_code, render_operation_link, render_retryable_badge,
    render_section, render_status, render_transport_chip,
};
use crate::model::{
    KeyValueRow, NormalizedAddress, NormalizedErrorRow, NormalizedFieldTable,
    NormalizedGenericTable, NormalizedOperation, NormalizedResponseRow,
};
use crate::value::Value;

struct TableConfig<'a> {
    title: &'a str,
    table_class: &'a str,
    headers: Vec<&'a str>,
    rows: Vec<Vec<String>>,
}

/// `renderOverviewTable`.
pub fn render_overview_table(
    operations: &[&NormalizedOperation],
    id_prefix: &str,
    chrome: Chrome,
) -> String {
    render_table(
        &TableConfig {
            title: "Operation Overview",
            table_class: "if-overview-table",
            headers: vec!["Operation", "Transport", "Pattern", "Address"],
            rows: operations
                .iter()
                .map(|operation| {
                    vec![
                        format!(
                            "<div class=\"if-stack\">{}</div><div class=\"if-subtle\">{}</div>",
                            render_operation_link(&operation.title, &operation.id, id_prefix),
                            render_code(&operation.id)
                        ),
                        render_transport_chip(&operation.transport),
                        escape_html(&operation.pattern),
                        match &operation.address {
                            Some(address) => format!(
                                "{}<br />{}",
                                escape_html(&address.label),
                                render_code(&address.value)
                            ),
                            None => "—".to_owned(),
                        },
                    ]
                })
                .collect(),
        },
        chrome,
    )
}

/// `renderAddressTable`.
pub fn render_address_table(address: &NormalizedAddress, chrome: Chrome) -> String {
    render_table(
        &TableConfig {
            title: "Address",
            table_class: "if-address-table",
            headers: vec!["Label", "Kind", "Method", "Value"],
            rows: vec![vec![
                escape_html(&address.label),
                escape_html(&address.kind),
                escape_html(&fallback_text(address.method.as_deref())),
                render_code(&address.value),
            ]],
        },
        chrome,
    )
}

/// `renderKeyValueTable`.
pub fn render_key_value_table(title: &str, rows: &[KeyValueRow], chrome: Chrome) -> String {
    if rows.is_empty() {
        return String::new();
    }
    render_table(
        &TableConfig {
            title,
            table_class: "if-meta-table",
            headers: vec!["Key", "Value"],
            rows: rows
                .iter()
                .map(|row| {
                    vec![
                        escape_html(&row.key),
                        if row.code == Some(true) {
                            render_code(&row.value)
                        } else {
                            escape_html(&row.value)
                        },
                    ]
                })
                .collect(),
        },
        chrome,
    )
}

/// `renderGenericTable`.
pub fn render_generic_table(table: &NormalizedGenericTable, chrome: Chrome) -> String {
    render_table(
        &TableConfig {
            title: &table.title,
            table_class: "if-generic-table",
            headers: table.columns.iter().map(|c| c.label).collect(),
            rows: table
                .rows
                .iter()
                .map(|row| {
                    table
                        .columns
                        .iter()
                        .map(|column| {
                            let value = row.get(column.key).map_or("", String::as_str);
                            if column.code == Some(true) {
                                render_code(value)
                            } else {
                                escape_html(value)
                            }
                        })
                        .collect()
                })
                .collect(),
        },
        chrome,
    )
}

/// `renderFieldTable`.
pub fn render_field_table(table: &NormalizedFieldTable, chrome: Chrome) -> String {
    render_table(
        &TableConfig {
            title: &table.title,
            table_class: "if-field-table",
            headers: vec!["Field", "Type", "Required", "Description", "Example"],
            rows: table
                .rows
                .iter()
                .map(|row| {
                    let enum_values = row.enum_values.as_deref().filter(|v| !v.is_empty());
                    let mut description = vec![fallback_text(row.description.as_deref())];
                    if let Some(values) = enum_values {
                        description.push(format!("Enum: {values}"));
                    }
                    vec![
                        format!(
                            "<span class=\"if-field-path\" style=\"--if-depth:{}\">{}</span>",
                            to_depth(row.depth),
                            escape_html(&row.path)
                        ),
                        format!(
                            "{}{}",
                            render_code(&row.type_name),
                            render_inline_metadata(enum_values, row.unit.as_deref())
                        ),
                        if row.required {
                            render_badge("Required", Some("required"))
                        } else {
                            render_badge("Optional", Some("optional"))
                        },
                        escape_html(
                            &description
                                .into_iter()
                                .filter(|part| !part.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        ),
                        escape_html(&fallback_text(row.example.as_deref())),
                    ]
                })
                .collect(),
        },
        chrome,
    )
}

/// `renderResponseTable`.
pub fn render_response_table(rows: &[NormalizedResponseRow], chrome: Chrome) -> String {
    if rows.is_empty() {
        return String::new();
    }
    render_table(
        &TableConfig {
            title: "Responses",
            table_class: "if-response-table",
            headers: vec!["Status", "Schema", "Content Type", "Description"],
            rows: rows
                .iter()
                .map(|row| {
                    vec![
                        render_status(&row.status),
                        match row.schema.as_deref().filter(|s| !s.is_empty()) {
                            Some(schema) => render_code(schema),
                            None => "—".to_owned(),
                        },
                        escape_html(&fallback_text(row.content_type.as_deref())),
                        escape_html(&fallback_text(row.description.as_deref())),
                    ]
                })
                .collect(),
        },
        chrome,
    )
}

/// `renderErrorTable`.
pub fn render_error_table(rows: &[NormalizedErrorRow], chrome: Chrome) -> String {
    if rows.is_empty() {
        return String::new();
    }
    render_table(
        &TableConfig {
            title: "Errors",
            table_class: "if-error-table",
            headers: vec!["Code", "Status", "Retryable", "Description"],
            rows: rows
                .iter()
                .map(|row| {
                    vec![
                        render_code(&row.code),
                        match row.status.as_deref().filter(|s| !s.is_empty()) {
                            Some(status) => render_status(status),
                            None => "—".to_owned(),
                        },
                        render_retryable_badge(retryable_of(row)),
                        escape_html(&row.description),
                    ]
                })
                .collect(),
        },
        chrome,
    )
}

/// The tri-state of `retryable`: only the booleans count.
pub fn retryable_of(row: &NormalizedErrorRow) -> Option<bool> {
    match row.retryable {
        Some(Value::Bool(flag)) => Some(flag),
        _ => None,
    }
}

fn render_inline_metadata(enum_values: Option<&str>, unit: Option<&str>) -> String {
    let mut details = Vec::new();
    if let Some(values) = enum_values.filter(|v| !v.is_empty()) {
        details.push(format!(
            "<span class=\"if-inline-meta\">Enum: {}</span>",
            escape_html(values)
        ));
    }
    if let Some(unit) = unit.filter(|u| !u.is_empty()) {
        details.push(format!(
            "<span class=\"if-inline-meta\">Unit: {}</span>",
            escape_html(unit)
        ));
    }
    if details.is_empty() {
        String::new()
    } else {
        format!("<div class=\"if-inline-list\">{}</div>", details.concat())
    }
}

/// The sections of an operation card, each with the id `include.tables`
/// selects it by, in drawing order. Tables the original leaves out (empty
/// key/value, response and error tables) are not listed.
pub fn operation_sections(
    operation: &NormalizedOperation,
    chrome: Chrome,
) -> Vec<(String, String)> {
    let mut sections: Vec<(String, String)> = Vec::new();
    if let Some(address) = &operation.address {
        sections.push(("address".into(), render_address_table(address, chrome)));
    }
    sections.push((
        "metadata".into(),
        render_key_value_table("Operation Metadata", &operation.meta_rows, chrome),
    ));
    sections.push((
        "bindings".into(),
        render_key_value_table("Bindings", &operation.binding_rows, chrome),
    ));
    sections.push((
        "delivery".into(),
        render_key_value_table("Delivery", &operation.delivery_rows, chrome),
    ));
    sections.push((
        "retry".into(),
        render_key_value_table("Retry", &operation.retry_rows, chrome),
    ));
    for table in &operation.generic_tables {
        sections.push((table.id.clone(), render_generic_table(table, chrome)));
    }
    for table in operation
        .parameter_tables
        .iter()
        .chain(&operation.message_tables)
    {
        sections.push((table.id.clone(), render_field_table(table, chrome)));
    }
    sections.push((
        "responses".into(),
        render_response_table(&operation.response_rows, chrome),
    ));
    sections.push((
        "errors".into(),
        render_error_table(&operation.error_rows, chrome),
    ));
    sections.retain(|(_, html)| !html.is_empty());
    sections
}

fn render_table(config: &TableConfig<'_>, chrome: Chrome) -> String {
    let title_class = to_class_token(config.title);
    let table_rows = config
        .rows
        .iter()
        .map(|row| {
            format!(
                "    <tr>\n{}\n    </tr>",
                row.iter()
                    .map(|cell| format!("      <td>{cell}</td>"))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let header_html = config
        .headers
        .iter()
        .map(|header| format!("      <th scope=\"col\">{}</th>", escape_html(header)))
        .collect::<Vec<_>>()
        .join("\n");

    let mut body = vec![
        format!(
            "  <div class=\"if-table-wrap if-table-wrap--{}\">",
            escape_attribute(&title_class)
        ),
        format!(
            "  <table class=\"{} if-table--{}\">",
            escape_attribute(config.table_class),
            escape_attribute(&title_class)
        ),
    ];
    if chrome.is_full() {
        body.push(format!(
            "    <caption>{}</caption>",
            escape_html(config.title)
        ));
    }
    body.extend([
        "    <thead>".to_owned(),
        "    <tr>".to_owned(),
        header_html,
        "    </tr>".to_owned(),
        "    </thead>".to_owned(),
        "    <tbody>".to_owned(),
        table_rows,
        "    </tbody>".to_owned(),
        "  </table>".to_owned(),
        "  </div>".to_owned(),
    ]);
    render_section(config.title, &body.join("\n"), chrome)
}
