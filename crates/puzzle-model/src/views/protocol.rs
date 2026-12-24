//! The protocol views (spec section 11): `operations`, `operation`,
//! `messages`, `schema`, `frame`, `frame-table`.

use std::fmt::Write as _;

use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, Column, ColumnSpec, Diagram, Out, Row, View, column, table};
use crate::domains::protocol::{
    API_KIND, Frame, FrameValue, MESSAGE_KIND, OPERATION_KIND, SCHEMA_KIND, local_pointer,
    parse_frame, unescape_token,
};
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[
    &OperationsView,
    &OperationView,
    &MessagesView,
    &SchemaView,
    &FrameView,
    &FrameTableView,
];

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct OperationsArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The API element id (`x-puzzle-id`).
    api: String,
    /// Only operations that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; every operations column when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum TableKind {
    Parameters,
    Request,
    Responses,
    Messages,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct OperationArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The operation element id.
    id: String,
    /// The tables to render; all four when omitted.
    #[serde(default)]
    tables: Option<Vec<TableKind>>,
    /// Only render when the operation applies to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// `pdf-table` directives written before each table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct MessagesArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The API element id (`x-puzzle-id`).
    api: String,
    /// Only messages that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[id, title, payload]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SchemaArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The protocol schema element id.
    id: String,
    /// Only render when the schema applies to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[name, type, required, description, example]` when
    /// omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct FrameArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The protocol schema element id.
    id: String,
    /// The figure caption; the schema title or id when omitted.
    #[serde(default)]
    title: Option<String>,
    /// Only render when the schema applies to this variant.
    #[serde(default)]
    variant: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct FrameTableArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The protocol schema element id.
    id: String,
    /// Only render when the schema applies to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[offset, size, name, bits, value, description]` when
    /// omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct OperationsView;

#[derive(Debug, Clone, Copy)]
struct OperationView;

#[derive(Debug, Clone, Copy)]
struct MessagesView;

#[derive(Debug, Clone, Copy)]
struct SchemaView;

#[derive(Debug, Clone, Copy)]
struct FrameView;

#[derive(Debug, Clone, Copy)]
struct FrameTableView;

fn api_of(element: &Element) -> &str {
    element
        .attrs
        .get("api")
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn require_variant(element: &Element, variant: Option<&str>) -> Result<(), Diagnostics> {
    if super::in_variant(element, variant) {
        Ok(())
    } else {
        Err(super::error(
            codes::E_MODEL_VIEW_EMPTY,
            format!("element `{}` does not apply to this variant", element.id),
        ))
    }
}

fn message_title(element: &Element) -> Option<&str> {
    element
        .attrs
        .get("title")
        .and_then(Value::as_str)
        .or_else(|| element.attrs.get("name").and_then(Value::as_str))
}

fn payload_label(element: &Element) -> Option<String> {
    let api = api_of(element);
    let payload = element.attrs.get("payload")?;
    if let Some(reference) = payload.get("$ref").and_then(Value::as_str) {
        if let Some(rest) = reference.strip_prefix("#/components/schemas/") {
            let token = rest.split('/').next()?;
            return Some(format!("{api}.{}", unescape_token(token)));
        }
        return Some(reference.to_owned());
    }
    Some(format!("{}.payload", element.id))
}

fn schema_type(value: &Value) -> Option<String> {
    match value.get("type") {
        Some(Value::String(name)) => Some(name.clone()),
        Some(Value::Array(names)) => {
            let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(" | "))
            }
        }
        Some(_) => None,
        None => {
            if value.get("properties").is_some() || value.get("additionalProperties").is_some() {
                Some("object".to_owned())
            } else if value.get("items").is_some() {
                Some("array".to_owned())
            } else {
                None
            }
        }
    }
}

fn description_of(value: &Value) -> Option<String> {
    value
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn example_of(value: &Value) -> Option<Value> {
    if let Some(example) = value.get("example")
        && !example.is_null()
    {
        return Some(example.clone());
    }
    if let Some(list) = value.get("examples").and_then(Value::as_array)
        && !list.is_empty()
    {
        if list.len() == 1 {
            return Some(list[0].clone());
        }
        let joined = list
            .iter()
            .filter_map(super::scalar_text)
            .collect::<Vec<_>>()
            .join(", ");
        return Some(Value::String(joined));
    }
    None
}

enum Resolved<'m> {
    Value {
        value: &'m Value,
        key: Option<String>,
    },
    Recursive,
}

fn resolve_schema<'m>(
    model: &'m Model,
    api: &str,
    root: &'m Value,
    schema: &'m Value,
    stack: &[String],
) -> Resolved<'m> {
    let mut current = schema;
    let mut last_key: Option<String> = None;
    let mut seen: Vec<String> = Vec::new();
    loop {
        let Some(object) = current.as_object() else {
            return Resolved::Value {
                value: current,
                key: last_key,
            };
        };
        let Some(reference) = object.get("$ref").and_then(Value::as_str) else {
            return Resolved::Value {
                value: current,
                key: last_key,
            };
        };
        let Some((target, key)) = resolve_ref_target(model, api, root, reference) else {
            return Resolved::Value {
                value: current,
                key: last_key,
            };
        };
        if stack.iter().any(|entry| entry == &key) || seen.iter().any(|entry| entry == &key) {
            return Resolved::Recursive;
        }
        seen.push(key.clone());
        last_key = Some(key);
        current = target;
    }
}

fn resolve_ref_target<'m>(
    model: &'m Model,
    api: &str,
    root: &'m Value,
    reference: &str,
) -> Option<(&'m Value, String)> {
    if let Some(rest) = reference.strip_prefix("#/components/schemas/") {
        let (token, tail) = match rest.split_once('/') {
            Some((token, tail)) => (token, Some(tail)),
            None => (rest, None),
        };
        let id = format!("{api}.{}", unescape_token(token));
        let element = model.element(&id)?;
        if element.kind != SCHEMA_KIND {
            return None;
        }
        return match tail {
            Some(tail) => Some((
                element.attrs.pointer(&format!("/{tail}"))?,
                format!("{id}#/{tail}"),
            )),
            None => Some((&element.attrs, id)),
        };
    }
    let pointer = local_pointer(reference)?;
    let value = if pointer.is_empty() {
        root
    } else {
        root.pointer(pointer)?
    };
    Some((value, reference.to_owned()))
}

fn schema_type_of(model: &Model, api: &str, schema: &Value) -> Option<String> {
    let stack: Vec<String> = Vec::new();
    match resolve_schema(model, api, schema, schema, &stack) {
        Resolved::Value { value, .. } => schema_type(value).or_else(|| schema_type(schema)),
        Resolved::Recursive => Some("(recursive)".to_owned()),
    }
}

#[derive(Debug, Clone)]
struct SchemaRow {
    name: String,
    type_text: Option<String>,
    required: bool,
    description: Option<String>,
    example: Option<Value>,
}

impl Row for SchemaRow {}

fn flatten_schema<'m>(
    model: &'m Model,
    api: &str,
    root: &'m Value,
    schema: &'m Value,
    stack: &mut Vec<String>,
    depth: usize,
    rows: &mut Vec<SchemaRow>,
) {
    match resolve_schema(model, api, root, schema, stack) {
        Resolved::Value { value, key } => {
            if let Some(key) = key {
                stack.push(key);
                flatten_structural(model, api, root, value, stack, depth, rows);
                stack.pop();
            } else {
                flatten_structural(model, api, root, value, stack, depth, rows);
            }
        }
        Resolved::Recursive => {}
    }
}

fn flatten_structural<'m>(
    model: &'m Model,
    api: &str,
    root: &'m Value,
    schema: &'m Value,
    stack: &mut Vec<String>,
    depth: usize,
    rows: &mut Vec<SchemaRow>,
) {
    if let Some(all_of) = schema.get("allOf").and_then(Value::as_array) {
        for sub in all_of {
            flatten_schema(model, api, root, sub, stack, depth, rows);
        }
    }
    if let Some(items) = schema.get("items") {
        flatten_schema(model, api, root, items, stack, depth, rows);
    }
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return;
    };
    let required: std::collections::BTreeSet<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map_or_else(std::collections::BTreeSet::new, |list| {
            list.iter().filter_map(Value::as_str).collect()
        });
    for (name, property) in properties {
        let row_name = format!("{}{name}", "└ ".repeat(depth));
        match resolve_schema(model, api, root, property, stack) {
            Resolved::Recursive => {
                rows.push(SchemaRow {
                    name: row_name,
                    type_text: Some("(recursive)".to_owned()),
                    required: required.contains(name.as_str()),
                    description: description_of(property),
                    example: example_of(property),
                });
            }
            Resolved::Value { value, key } => {
                let type_text = schema_type(value).or_else(|| schema_type(property));
                let description = description_of(property).or_else(|| description_of(value));
                let example = example_of(property).or_else(|| example_of(value));
                rows.push(SchemaRow {
                    name: row_name,
                    type_text,
                    required: required.contains(name.as_str()),
                    description,
                    example,
                });
                if let Some(key) = key {
                    stack.push(key);
                    flatten_structural(model, api, root, value, stack, depth + 1, rows);
                    stack.pop();
                } else {
                    flatten_structural(model, api, root, value, stack, depth + 1, rows);
                }
            }
        }
    }
}

fn flatten_element(model: &Model, element: &Element) -> Vec<SchemaRow> {
    let api = api_of(element);
    let mut rows = Vec::new();
    let mut stack = vec![element.id.clone()];
    flatten_schema(
        model,
        api,
        &element.attrs,
        &element.attrs,
        &mut stack,
        0,
        &mut rows,
    );
    rows
}

fn flatten_inline(model: &Model, api: &str, schema: &Value) -> Vec<SchemaRow> {
    let mut rows = Vec::new();
    let mut stack = Vec::new();
    flatten_schema(model, api, schema, schema, &mut stack, 0, &mut rows);
    rows
}

fn schema_columns() -> [Column<'static, SchemaRow>; 5] {
    [
        column("name", "名前", |row: &SchemaRow| {
            Cell::text(Some(row.name.as_str()))
        }),
        column("type", "型", |row: &SchemaRow| {
            Cell::text(row.type_text.as_deref())
        }),
        column("required", "必須", |row: &SchemaRow| {
            Cell::text(row.required.then_some("yes"))
        }),
        column("description", "説明", |row: &SchemaRow| {
            Cell::text(row.description.as_deref())
        }),
        column("example", "例", |row: &SchemaRow| {
            Cell::of(row.example.as_ref())
        }),
    ]
}

fn render_schema_rows(
    out: &mut Out,
    rows: &[SchemaRow],
    specs: Option<&[ColumnSpec]>,
    directives: &[String],
) -> Result<(), Diagnostics> {
    let columns = schema_columns();
    table(
        out,
        &columns,
        specs,
        &["name", "type", "required", "description", "example"],
        rows,
        directives,
    )
}

fn schema_from_content(value: &Value) -> Option<&Value> {
    let content = value.get("content")?.as_object()?;
    let media = content
        .get("application/json")
        .or_else(|| content.values().next())?;
    media.get("schema")
}

#[derive(Debug, Clone)]
struct ParameterRow {
    name: Option<String>,
    location: Option<String>,
    type_text: Option<String>,
    required: bool,
    description: Option<String>,
    example: Option<Value>,
}

impl Row for ParameterRow {}

fn render_parameters(
    model: &Model,
    api: &str,
    element: &Element,
    out: &mut Out,
    directives: &[String],
) -> Result<bool, Diagnostics> {
    let Some(parameters) = element.attrs.get("parameters").and_then(Value::as_array) else {
        return Ok(false);
    };
    let rows: Vec<ParameterRow> = parameters
        .iter()
        .filter_map(|parameter| {
            let object = parameter.as_object()?;
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let location = object.get("in").and_then(Value::as_str).map(str::to_owned);
            let schema = object.get("schema");
            let type_text = schema.and_then(|schema| schema_type_of(model, api, schema));
            let required = object
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || location.as_deref() == Some("path");
            let description = object
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let example = object
                .get("example")
                .filter(|value| !value.is_null())
                .cloned()
                .or_else(|| schema.and_then(example_of));
            Some(ParameterRow {
                name,
                location,
                type_text,
                required,
                description,
                example,
            })
        })
        .collect();
    if rows.is_empty() {
        return Ok(false);
    }
    let columns = [
        column("name", "名前", |row: &ParameterRow| {
            Cell::text(row.name.as_deref())
        }),
        column("in", "場所", |row: &ParameterRow| {
            Cell::text(row.location.as_deref())
        }),
        column("type", "型", |row: &ParameterRow| {
            Cell::text(row.type_text.as_deref())
        }),
        column("required", "必須", |row: &ParameterRow| {
            Cell::text(row.required.then_some("yes"))
        }),
        column("description", "説明", |row: &ParameterRow| {
            Cell::text(row.description.as_deref())
        }),
        column("example", "例", |row: &ParameterRow| {
            Cell::of(row.example.as_ref())
        }),
    ];
    table(
        out,
        &columns,
        None,
        &["name", "in", "type", "required", "description", "example"],
        &rows,
        directives,
    )?;
    Ok(true)
}

fn render_request(
    model: &Model,
    api: &str,
    element: &Element,
    out: &mut Out,
    directives: &[String],
) -> Result<bool, Diagnostics> {
    let Some(body) = element.attrs.get("requestBody") else {
        return Ok(false);
    };
    let Some(schema) = schema_from_content(body) else {
        return Ok(false);
    };
    let rows = flatten_inline(model, api, schema);
    if rows.is_empty() {
        return Ok(false);
    }
    render_schema_rows(out, &rows, None, directives)?;
    Ok(true)
}

#[derive(Debug, Clone)]
struct ResponseRow {
    status: Option<String>,
    name: Option<String>,
    type_text: Option<String>,
    required: bool,
    description: Option<String>,
    example: Option<Value>,
}

impl Row for ResponseRow {}

fn render_responses(
    model: &Model,
    api: &str,
    element: &Element,
    out: &mut Out,
    directives: &[String],
) -> Result<bool, Diagnostics> {
    let Some(responses) = element.attrs.get("responses").and_then(Value::as_object) else {
        return Ok(false);
    };
    let mut rows = Vec::new();
    for (status, response) in responses {
        let description = response
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned);
        rows.push(ResponseRow {
            status: Some(status.clone()),
            name: None,
            type_text: None,
            required: false,
            description,
            example: None,
        });
        if let Some(schema) = schema_from_content(response) {
            for row in flatten_inline(model, api, schema) {
                rows.push(ResponseRow {
                    status: Some(status.clone()),
                    name: Some(row.name),
                    type_text: row.type_text,
                    required: row.required,
                    description: row.description,
                    example: row.example,
                });
            }
        }
    }
    if rows.is_empty() {
        return Ok(false);
    }
    let columns = [
        column("status", "ステータス", |row: &ResponseRow| {
            Cell::text(row.status.as_deref())
        }),
        column("name", "名前", |row: &ResponseRow| {
            Cell::text(row.name.as_deref())
        }),
        column("type", "型", |row: &ResponseRow| {
            Cell::text(row.type_text.as_deref())
        }),
        column("required", "必須", |row: &ResponseRow| {
            Cell::text(row.required.then_some("yes"))
        }),
        column("description", "説明", |row: &ResponseRow| {
            Cell::text(row.description.as_deref())
        }),
        column("example", "例", |row: &ResponseRow| {
            Cell::of(row.example.as_ref())
        }),
    ];
    table(
        out,
        &columns,
        None,
        &[
            "status",
            "name",
            "type",
            "required",
            "description",
            "example",
        ],
        &rows,
        directives,
    )?;
    Ok(true)
}

fn component_ref_id(api: &str, value: &Value, section: &str) -> Option<String> {
    let reference = value.get("$ref").and_then(Value::as_str)?;
    let prefix = format!("#/components/{section}/");
    let rest = reference.strip_prefix(&prefix)?;
    let token = rest.split('/').next()?;
    Some(format!("{api}.{}", unescape_token(token)))
}

#[derive(Debug, Clone)]
struct OperationMessageRow {
    message: Option<String>,
    name: Option<String>,
    type_text: Option<String>,
    required: bool,
    description: Option<String>,
    example: Option<Value>,
}

impl Row for OperationMessageRow {
    fn element(&self) -> Option<&str> {
        self.message.as_deref()
    }
}

fn operation_message_ids(model: &Model, api: &str, element: &Element) -> Vec<String> {
    if let Some(list) = element.attrs.get("messages").and_then(Value::as_array) {
        let ids: Vec<String> = list
            .iter()
            .filter_map(|value| component_ref_id(api, value, "messages"))
            .collect();
        if !ids.is_empty() {
            return ids;
        }
    }
    if let Some(channel_id) = element.attrs.get("channel").and_then(Value::as_str)
        && let Some(channel) = model.element(channel_id)
        && let Some(messages) = channel.attrs.get("messages").and_then(Value::as_object)
    {
        return messages
            .values()
            .filter_map(|value| component_ref_id(api, value, "messages"))
            .collect();
    }
    Vec::new()
}

fn render_operation_messages(
    model: &Model,
    api: &str,
    element: &Element,
    out: &mut Out,
    directives: &[String],
) -> Result<bool, Diagnostics> {
    let mut rows = Vec::new();
    for id in operation_message_ids(model, api, element) {
        let Some(message) = model.element(&id) else {
            continue;
        };
        if message.kind != MESSAGE_KIND {
            continue;
        }
        let title = message_title(message).map(str::to_owned);
        let payload = message.attrs.get("payload");
        let type_text = payload.and_then(|payload| schema_type_of(model, api, payload));
        let description = message
            .attrs
            .get("description")
            .and_then(Value::as_str)
            .or_else(|| message.attrs.get("summary").and_then(Value::as_str))
            .map(str::to_owned);
        rows.push(OperationMessageRow {
            message: Some(id.clone()),
            name: title,
            type_text,
            required: false,
            description,
            example: None,
        });
        if let Some(payload) = payload {
            for row in flatten_inline(model, api, payload) {
                rows.push(OperationMessageRow {
                    message: Some(id.clone()),
                    name: Some(row.name),
                    type_text: row.type_text,
                    required: row.required,
                    description: row.description,
                    example: row.example,
                });
            }
        }
    }
    if rows.is_empty() {
        return Ok(false);
    }
    let columns = [
        column("message", "メッセージ", |row: &OperationMessageRow| {
            Cell::text(row.message.as_deref())
        }),
        column("name", "名前", |row: &OperationMessageRow| {
            Cell::text(row.name.as_deref())
        }),
        column("type", "型", |row: &OperationMessageRow| {
            Cell::text(row.type_text.as_deref())
        }),
        column("required", "必須", |row: &OperationMessageRow| {
            Cell::text(row.required.then_some("yes"))
        }),
        column("description", "説明", |row: &OperationMessageRow| {
            Cell::text(row.description.as_deref())
        }),
        column("example", "例", |row: &OperationMessageRow| {
            Cell::of(row.example.as_ref())
        }),
    ];
    table(
        out,
        &columns,
        None,
        &[
            "message",
            "name",
            "type",
            "required",
            "description",
            "example",
        ],
        &rows,
        directives,
    )?;
    Ok(true)
}

impl View for OperationsView {
    fn name(&self) -> &'static str {
        "operations"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<OperationsArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: OperationsArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        super::target(model, &args.api, API_KIND)?;
        let rows: Vec<&Element> = model
            .of_kind(OPERATION_KIND)
            .filter(|element| api_of(element) == args.api.as_str())
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |element: &&Element| {
                Cell::Text(element.id.clone())
            }),
            column("method", "メソッド", |element: &&Element| {
                Cell::attr(element, "method")
            }),
            column(
                "address",
                "パスかチャンネル",
                |element: &&Element| Cell::attr(element, "address"),
            ),
            column("summary", "概要", |element: &&Element| {
                Cell::attr(element, "summary")
            }),
            column("action", "送受信", |element: &&Element| {
                Cell::attr(element, "action")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "method", "address", "summary", "action"],
            &rows,
            &args.table,
        )
    }
}

impl View for OperationView {
    fn name(&self) -> &'static str {
        "operation"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<OperationArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: OperationArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let element = super::target(model, &args.id, OPERATION_KIND)?;
        out.about(element);
        require_variant(element, args.variant.as_deref())?;
        let kinds = args.tables.unwrap_or_else(|| {
            vec![
                TableKind::Parameters,
                TableKind::Request,
                TableKind::Responses,
                TableKind::Messages,
            ]
        });
        if kinds.is_empty() {
            return Err(super::error(codes::E_MODEL_VIEW, "`tables` is empty"));
        }
        let api = api_of(element);
        let mut sections = Vec::new();
        for kind in kinds {
            let mut section = Out {
                owner: out.owner.clone(),
                ..Out::default()
            };
            let rendered = match kind {
                TableKind::Parameters => {
                    render_parameters(model, api, element, &mut section, &args.table)?
                }
                TableKind::Request => {
                    render_request(model, api, element, &mut section, &args.table)?
                }
                TableKind::Responses => {
                    render_responses(model, api, element, &mut section, &args.table)?
                }
                TableKind::Messages => {
                    render_operation_messages(model, api, element, &mut section, &args.table)?
                }
            };
            if rendered {
                sections.push(section);
            }
        }
        if sections.is_empty() {
            return Err(super::error(
                codes::E_MODEL_VIEW_EMPTY,
                "the operation has none of the selected tables",
            ));
        }
        for (index, section) in sections.into_iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.append(section);
        }
        Ok(())
    }
}

impl View for MessagesView {
    fn name(&self) -> &'static str {
        "messages"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<MessagesArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: MessagesArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        super::target(model, &args.api, API_KIND)?;
        let rows: Vec<&Element> = model
            .of_kind(MESSAGE_KIND)
            .filter(|element| api_of(element) == args.api.as_str())
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |element: &&Element| {
                Cell::Text(element.id.clone())
            }),
            column("name", "名前", |element: &&Element| {
                Cell::attr(element, "name")
            }),
            column("title", "タイトル", |element: &&Element| {
                Cell::text(message_title(element))
            }),
            column("payload", "ペイロード", |element: &&Element| {
                let label = payload_label(element);
                Cell::text(label.as_deref())
            }),
            column("summary", "概要", |element: &&Element| {
                Cell::attr(element, "summary")
            }),
            column("description", "説明", |element: &&Element| {
                Cell::attr(element, "description")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "title", "payload"],
            &rows,
            &args.table,
        )
    }
}

impl View for SchemaView {
    fn name(&self) -> &'static str {
        "schema"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<SchemaArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: SchemaArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let element = super::target(model, &args.id, SCHEMA_KIND)?;
        out.about(element);
        require_variant(element, args.variant.as_deref())?;
        let rows = flatten_element(model, element);
        render_schema_rows(out, &rows, args.columns.as_deref(), &args.table)
    }
}

fn schema_with_frame<'m>(
    model: &'m Model,
    id: &str,
    variant: Option<&str>,
) -> Result<(&'m Element, Frame), Diagnostics> {
    let element = super::target(model, id, SCHEMA_KIND)?;
    let Some(value) = element.extensions.get("x-puzzle-frame") else {
        return Err(super::error(
            codes::E_MODEL_VIEW_TARGET,
            format!("schema `{id}` has no x-puzzle-frame"),
        ));
    };
    let frame = parse_frame(value).map_err(|error| {
        super::error(
            codes::E_MODEL_VIEW,
            format!("invalid x-puzzle-frame on `{id}`: {error}"),
        )
    })?;
    require_variant(element, variant)?;
    Ok((element, frame))
}

impl View for FrameView {
    fn name(&self) -> &'static str {
        "frame"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<FrameArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: FrameArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let (element, frame) = schema_with_frame(model, &args.id, args.variant.as_deref())?;
        out.about(element);
        if frame.fields.is_empty() {
            return Err(super::error(
                codes::E_MODEL_VIEW_EMPTY,
                "the frame has no fields",
            ));
        }
        let cols = frame
            .fields
            .iter()
            .map(|field| field.bytes.drawn_bytes())
            .fold(0u64, u64::saturating_add);
        let mut body = format!("cols: {cols}\n");
        let mut cursor = 1u64;
        for (index, field) in frame.fields.iter().enumerate() {
            let drawn = field.bytes.drawn_bytes();
            let range = if drawn == 1 {
                format!("B{cursor}")
            } else {
                format!("B{cursor}-{}", cursor.saturating_add(drawn - 1))
            };
            let raw_label = if field.bytes.is_variable() {
                format!("{} (variable)", field.name)
            } else {
                field.name.clone()
            };
            let label = raw_label
                .replace(['\n', '\r'], " ")
                .replace('@', "＠")
                .replace('=', "＝");
            let mut line = format!("{range}: {label}");
            if let Some(value) = &field.value {
                let value = value.text().replace(['\n', '\r'], " ").replace('@', "＠");
                line.push_str(" = ");
                line.push_str(&value);
            }
            let _ = write!(line, " @data role=f{}", index + 1);
            body.push_str(&line);
            body.push('\n');
            cursor = cursor.saturating_add(drawn);
        }
        let title = args
            .title
            .as_deref()
            .or(element.title.as_deref())
            .unwrap_or(element.id.as_str());
        super::fence(out, Diagram::Packet, Some(title), &body);
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct FrameRow {
    offset: Option<u64>,
    size: String,
    name: String,
    bits: Vec<String>,
    value: Option<String>,
    description: Option<String>,
}

impl Row for FrameRow {}

impl View for FrameTableView {
    fn name(&self) -> &'static str {
        "frame-table"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<FrameTableArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: FrameTableArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let (element, frame) = schema_with_frame(model, &args.id, args.variant.as_deref())?;
        out.about(element);
        let properties = element.attrs.get("properties").and_then(Value::as_object);
        let mut rows = Vec::new();
        let mut offset = 0u64;
        let mut offset_known = true;
        for field in &frame.fields {
            let field_offset = offset_known.then_some(offset);
            let size = if let Some(bytes) = field.bytes.fixed() {
                offset = offset.saturating_add(bytes);
                bytes.to_string()
            } else {
                offset_known = false;
                "variable".to_owned()
            };
            let bits = match &field.bits {
                Some(list) => list
                    .iter()
                    .map(|bit| format!("{}: {}", bit.bits, bit.name))
                    .collect(),
                None => Vec::new(),
            };
            let description = properties
                .and_then(|properties| properties.get(&field.name))
                .and_then(|property| property.get("description"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let value = field.value.as_ref().map(FrameValue::text);
            rows.push(FrameRow {
                offset: field_offset,
                size,
                name: field.name.clone(),
                bits,
                value,
                description,
            });
        }
        if rows.is_empty() {
            return Err(super::error(
                codes::E_MODEL_VIEW_EMPTY,
                "the frame has no fields",
            ));
        }
        let columns = [
            column("offset", "オフセット", |row: &FrameRow| {
                let offset = row.offset.map(|value| value.to_string());
                Cell::text(offset.as_deref())
            }),
            column("size", "バイト数", |row: &FrameRow| {
                Cell::text(Some(row.size.as_str()))
            }),
            column("name", "名前", |row: &FrameRow| {
                Cell::text(Some(row.name.as_str()))
            }),
            column("bits", "ビット", |row: &FrameRow| {
                Cell::List(row.bits.clone())
            }),
            column("value", "値", |row: &FrameRow| {
                Cell::text(row.value.as_deref())
            }),
            column("description", "説明", |row: &FrameRow| {
                Cell::text(row.description.as_deref())
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["offset", "size", "name", "bits", "value", "description"],
            &rows,
            &args.table,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Ws, first_code, view};

    const OPENAPI: &str = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths:
  /readings:
    get:
      operationId: listReadings
      summary: List readings
      x-puzzle-variants: [std]
      parameters:
        - name: limit
          in: query
          description: Maximum rows
          schema: {type: integer, example: 10}
      responses:
        '200':
          description: Latest readings
          content:
            application/json:
              schema:
                type: array
                items:
                  $ref: '#/components/schemas/Reading'
components:
  schemas:
    Reading:
      type: object
      required: [value]
      properties:
        value: {type: integer, description: Measured value, example: 42}
        sensor:
          $ref: '#/components/schemas/Sensor'
    Sensor:
      type: object
      properties:
        serial: {type: string, example: SG-0001}
    Node:
      type: object
      properties:
        child:
          $ref: '#/components/schemas/Node'
";

    const ASYNCAPI: &str = "\
asyncapi: 3.0.0
info: {title: Gateway MQTT, version: 1.0.0, x-puzzle-id: mqtt}
channels:
  readings:
    address: sensors/{serial}/reading
    messages:
      reading:
        $ref: '#/components/messages/ReadingMessage'
operations:
  publishReading:
    action: send
    channel:
      $ref: '#/channels/readings'
    summary: Publish a reading
components:
  messages:
    ReadingMessage:
      name: ReadingMessage
      title: Reading
      x-puzzle-variants: [std]
      payload:
        $ref: '#/components/schemas/ReadingFrame'
  schemas:
    ReadingFrame:
      type: object
      required: [header, payload]
      properties:
        header: {type: integer, description: Frame magic}
        payload: {type: string, description: Body}
      x-puzzle-frame:
        byte-order: big
        fields:
          - {name: header, bytes: 1, value: \"0xE1\"}
          - {name: payload, bytes: variable, length-from: header}
";

    fn model() -> Model {
        Ws::new(&["api/openapi.yaml", "api/asyncapi.yaml"])
            .variants(&["std", "pro"])
            .file("model/api/openapi.yaml", OPENAPI)
            .file("model/api/asyncapi.yaml", ASYNCAPI)
            .model()
    }

    #[test]
    fn operations_view_renders_openapi_and_asyncapi_rows() {
        let model = model();
        assert_eq!(
            view(&model, "view: operations\napi: gw\n").unwrap(),
            "\
| ID | メソッド | パスかチャンネル | 概要 | 送受信 |
| --- | --- | --- | --- | --- |
| gw.listReadings | GET | /readings | List readings | - |
"
        );
        assert_eq!(
            view(&model, "view: operations\napi: mqtt\n").unwrap(),
            "\
| ID | メソッド | パスかチャンネル | 概要 | 送受信 |
| --- | --- | --- | --- | --- |
| mqtt.publishReading | - | sensors/{serial}/reading | Publish a reading | send |
"
        );
    }

    #[test]
    fn operation_view_renders_parameters_and_responses() {
        let out = view(
            &model(),
            "view: operation\nid: gw.listReadings\ntables: [parameters, responses]\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| 名前 | 場所 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- | --- |
| limit | query | integer | - | Maximum rows | 10 |

| ステータス | 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- | --- |
| 200 | - | - | - | Latest readings | - |
| 200 | sensor | object | - | - | - |
| 200 | └ serial | string | - | - | SG-0001 |
| 200 | value | integer | yes | Measured value | 42 |
"
        );
    }

    #[test]
    fn operation_view_renders_asyncapi_messages() {
        let out = view(
            &model(),
            "view: operation\nid: mqtt.publishReading\ntables: [messages]\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| メッセージ | 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- | --- |
| mqtt.ReadingMessage | Reading | object | - | - | - |
| mqtt.ReadingMessage | header | integer | yes | Frame magic | - |
| mqtt.ReadingMessage | payload | string | yes | Body | - |
"
        );
    }

    #[test]
    fn messages_view_lists_asyncapi_messages() {
        let out = view(&model(), "view: messages\napi: mqtt\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | タイトル | ペイロード |
| --- | --- | --- |
| mqtt.ReadingMessage | Reading | mqtt.ReadingFrame |
"
        );
    }

    #[test]
    fn schema_view_flattens_nested_refs_and_stops_cycles() {
        let model = model();
        assert_eq!(
            view(&model, "view: schema\nid: gw.Reading\n").unwrap(),
            "\
| 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- |
| sensor | object | - | - | - |
| └ serial | string | - | - | SG-0001 |
| value | integer | yes | Measured value | 42 |
"
        );
        assert_eq!(
            view(&model, "view: schema\nid: gw.Node\n").unwrap(),
            "\
| 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- |
| child | (recursive) | - | - | - |
"
        );
    }

    #[test]
    fn frame_view_renders_a_packet() {
        let out = view(
            &model(),
            "view: frame\nid: mqtt.ReadingFrame\ntitle: Reading frame\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
```packet
title: Reading frame
cols: 2
B1: header = 0xE1 @data role=f1
B2: payload (variable) @data role=f2
```
"
        );
    }

    #[test]
    fn frame_table_view_renders_fields() {
        let out = view(&model(), "view: frame-table\nid: mqtt.ReadingFrame\n").unwrap();
        assert_eq!(
            out,
            "\
| オフセット | バイト数 | 名前 | ビット | 値 | 説明 |
| --- | --- | --- | --- | --- | --- |
| 0 | 1 | header | - | 0xE1 | Frame magic |
| 1 | variable | payload | - | - | Body |
"
        );
    }

    #[test]
    fn inline_message_payload_is_a_schema_element_with_a_frame() {
        let body = "\
asyncapi: 3.0.0
info: {title: Gateway MQTT, version: 1.0.0, x-puzzle-id: mqtt}
channels: {}
operations: {}
components:
  messages:
    StatusMessage:
      name: StatusMessage
      title: Status
      payload:
        type: object
        title: Status frame
        required: [kind, state]
        properties:
          kind: {type: integer, description: Message kind}
          state: {type: string, description: State}
        x-puzzle-frame:
          byte-order: little
          fields:
            - {name: kind, bytes: 1, value: 1}
            - {name: state, bytes: 1}
    TelemetryMessage:
      name: TelemetryMessage
      title: Telemetry
      payload:
        type: object
        properties:
          value: {type: integer}
";
        let model = Ws::new(&["api/asyncapi.yaml"])
            .file("model/api/asyncapi.yaml", body)
            .model();
        let status = model.element("mqtt.StatusMessage.payload").unwrap();
        assert_eq!(status.kind, SCHEMA_KIND);
        assert_eq!(status.title.as_deref(), Some("Status frame"));
        let telemetry = model.element("mqtt.TelemetryMessage.payload").unwrap();
        assert_eq!(telemetry.kind, SCHEMA_KIND);
        assert_eq!(telemetry.title.as_deref(), Some("TelemetryMessage payload"));
        assert_eq!(
            view(&model, "view: messages\napi: mqtt\n").unwrap(),
            "\
| ID | タイトル | ペイロード |
| --- | --- | --- |
| mqtt.StatusMessage | Status | mqtt.StatusMessage.payload |
| mqtt.TelemetryMessage | Telemetry | mqtt.TelemetryMessage.payload |
"
        );
        assert_eq!(
            view(
                &model,
                "view: frame-table\nid: mqtt.StatusMessage.payload\n"
            )
            .unwrap(),
            "\
| オフセット | バイト数 | 名前 | ビット | 値 | 説明 |
| --- | --- | --- | --- | --- | --- |
| 0 | 1 | kind | - | 1 | Message kind |
| 1 | 1 | state | - | - | State |
"
        );
    }

    #[test]
    fn view_errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: operations\napi: nope\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: operations\napi: gw\ncolumns: [id, colour]\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: operations\napi: gw\nvariant: pro\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(&model, "view: operation\nid: gw.nope\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: messages\napi: mqtt\nvariant: pro\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(&model, "view: schema\nid: gw.nope\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: frame\nid: gw.Reading\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: frame-table\nid: gw.Reading\n")),
            codes::E_MODEL_VIEW_TARGET
        );
    }

    #[test]
    fn frame_view_sanitizes_packet_entry_delimiters() {
        let body = "\
asyncapi: 3.0.0
info: {title: Gateway MQTT, version: 1.0.0, x-puzzle-id: mqtt}
channels: {}
operations: {}
components:
  schemas:
    Raw:
      x-puzzle-frame:
        byte-order: big
        fields:
          - {name: \"a @b = c\", bytes: 1, value: \"x @y\"}
          - {name: \"len @n\", bytes: variable}
";
        let model = Ws::new(&["api/asyncapi.yaml"])
            .file("model/api/asyncapi.yaml", body)
            .model();
        let out = view(&model, "view: frame\nid: mqtt.Raw\ntitle: Raw frame\n").unwrap();
        assert_eq!(
            out,
            "\
```packet
title: Raw frame
cols: 2
B1: a ＠b ＝ c = x ＠y @data role=f1
B2: len ＠n (variable) @data role=f2
```
"
        );
    }

    #[test]
    fn cyclic_component_refs_keep_their_data_and_stop_recursion() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths:
  /nodes:
    get:
      operationId: listNodes
      parameters:
        - $ref: '#/components/parameters/LoopParam'
      requestBody:
        $ref: '#/components/requestBodies/LoopBody'
      responses:
        '200':
          $ref: '#/components/responses/LoopResponse'
components:
  parameters:
    LoopParam:
      $ref: '#/components/parameters/LoopParam'
      name: limit
      in: query
      description: Maximum rows
      schema: {type: integer}
  requestBodies:
    LoopBody:
      $ref: '#/components/requestBodies/LoopBody'
      required: true
      content:
        application/json:
          schema:
            type: object
            properties:
              interval: {type: integer}
  responses:
    LoopResponse:
      $ref: '#/components/responses/LoopResponse'
      description: Looping response
      content:
        application/json:
          schema:
            $ref: '#/components/schemas/Node'
  schemas:
    Node:
      type: object
      properties:
        next:
          $ref: '#/components/schemas/Node'
        value: {type: integer}
";
        let model = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .model();
        let operation = model.element("gw.listNodes").unwrap();
        assert_eq!(
            operation.attrs["parameters"][0]["$ref"],
            "#/components/parameters/LoopParam"
        );
        assert_eq!(
            operation.attrs["requestBody"]["$ref"],
            "#/components/requestBodies/LoopBody"
        );
        assert_eq!(
            operation.attrs["responses"]["200"]["$ref"],
            "#/components/responses/LoopResponse"
        );
        assert_eq!(
            view(
                &model,
                "view: operation\nid: gw.listNodes\ntables: [parameters]\n"
            )
            .unwrap(),
            "\
| 名前 | 場所 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- | --- |
| limit | query | integer | - | Maximum rows | - |
"
        );
        assert_eq!(
            view(
                &model,
                "view: operation\nid: gw.listNodes\ntables: [request]\n"
            )
            .unwrap(),
            "\
| 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- |
| interval | integer | - | - | - |
"
        );
        assert_eq!(
            view(
                &model,
                "view: operation\nid: gw.listNodes\ntables: [responses]\n"
            )
            .unwrap(),
            "\
| ステータス | 名前 | 型 | 必須 | 説明 | 例 |
| --- | --- | --- | --- | --- | --- |
| 200 | - | - | - | Looping response | - |
| 200 | next | (recursive) | - | - | - |
| 200 | value | integer | - | - | - |
"
        );
    }
}
