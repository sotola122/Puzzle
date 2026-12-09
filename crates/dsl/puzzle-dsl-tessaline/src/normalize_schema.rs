// Ported from sotola122/Tessaline src/normalizer-schema.ts (MIT, Copyright sotola122)
//
//! Schema flattening: parameter, message, response and example tables.

use std::borrow::Cow;

use indexmap::IndexMap;

use crate::model::{
    NormalizedExample, NormalizedFieldRow, NormalizedFieldTable, NormalizedResponseRow,
};
use crate::normalize_records::format_primitive;
use crate::value::{Value, json_stringify};

static NULL: Value = Value::Null;

/// The `components.schemas` mapping of `spec`, when there is one.
fn component_schemas(spec: Option<&Value>) -> Option<&Value> {
    spec?.get("components")?.get("schemas")
}

/// `resolveSchema`: a string names a component schema (or, when it is not
/// one, a bare type); an object is its own schema.
pub fn resolve_schema<'a>(spec: Option<&'a Value>, schema: &'a Value) -> Cow<'a, Value> {
    let Value::Str(name) = schema else {
        return Cow::Borrowed(schema);
    };
    match component_schemas(spec)
        .and_then(|schemas| schemas.get(name))
        .filter(|found| !matches!(found, Value::Null))
    {
        Some(found) => Cow::Borrowed(found),
        None => Cow::Owned(Value::map_from_pairs(vec![(
            "type".to_owned(),
            Value::Str(name.clone()),
        )])),
    }
}

/// `schemaNameOrType`.
pub fn schema_name_or_type(spec: Option<&Value>, schema: &Value) -> String {
    match schema {
        Value::Str(name) => name.clone(),
        other => type_of(&resolve_schema(spec, other)),
    }
}

fn type_of(schema: &Value) -> String {
    schema.get("type").map_or_default(Value::js_string)
}

/// `isSchemaSpec`: an object whose `type` is a string.
pub fn is_schema_spec(value: &Value) -> bool {
    matches!(value.get("type"), Some(Value::Str(_)))
}

/// `normalizeParameterTables`. Parameter groups are resolved without the
/// spec's components, as in the original.
pub fn normalize_parameter_tables(operation: &Value) -> Vec<NormalizedFieldTable> {
    let Some(Value::Map(groups)) = operation.get("parameters") else {
        return Vec::new();
    };
    groups
        .iter()
        .map(|(group, fields)| NormalizedFieldTable {
            id: format!("parameters.{group}"),
            title: format!("{} Parameters", capitalize(group)),
            rows: match fields {
                Value::Map(fields) => fields
                    .iter()
                    .flat_map(|(name, field)| flatten_field_rows(None, name, field, 0))
                    .collect(),
                _ => Vec::new(),
            },
        })
        .collect()
}

/// `normalizeMessageTables`.
pub fn normalize_message_tables(spec: &Value, operation: &Value) -> Vec<NormalizedFieldTable> {
    let mut tables = Vec::new();
    if let Some(request) = operation.get("request").filter(|m| m.truthy()) {
        tables.push(create_message_table(spec, request, "Request", "request"));
    }
    if let Some(response) = operation.get("response").filter(|m| m.truthy()) {
        tables.push(create_message_table(spec, response, "Response", "response"));
    }
    if let Some(message) = operation.get("message").filter(|m| m.truthy()) {
        tables.push(create_message_table(
            spec,
            message,
            &title_from_role(message.get("role").and_then(Value::as_str), "Message"),
            "message",
        ));
    }
    if let Some(Value::Seq(messages)) = operation.get("messages") {
        for (index, message) in messages.iter().enumerate() {
            let title = message
                .get("title")
                .and_then(Value::as_str)
                .or_else(|| message.get("id").and_then(Value::as_str))
                .map_or_else(
                    || {
                        title_from_role(
                            message.get("role").and_then(Value::as_str),
                            &format!("Message {}", index + 1),
                        )
                    },
                    str::to_owned,
                );
            tables.push(create_message_table(
                spec,
                message,
                &title,
                &format!("messages.{}", index + 1),
            ));
        }
    }
    tables
}

/// `normalizeResponseRows`.
pub fn normalize_response_rows(spec: &Value, operation: &Value) -> Vec<NormalizedResponseRow> {
    let mut rows = Vec::new();
    if let Some(response) = operation.get("response").filter(|r| r.truthy()) {
        rows.push(NormalizedResponseRow {
            status: "response".to_owned(),
            schema: Some(schema_name_or_type(
                Some(spec),
                response.get("schema").unwrap_or(&NULL),
            )),
            content_type: owned_str(response.get("contentType")),
            description: owned_str(response.get("title")),
        });
    }
    if let Some(Value::Map(responses)) = operation.get("responses") {
        for (status, response) in responses {
            rows.push(NormalizedResponseRow {
                status: status.clone(),
                schema: response
                    .get("schema")
                    .map(|schema| schema_name_or_type(Some(spec), schema)),
                content_type: owned_str(response.get("contentType")),
                description: owned_str(response.get("description")),
            });
        }
    }
    rows
}

/// `normalizeExamples`: string values as written, everything else as
/// two-space JSON.
pub fn normalize_examples(examples: Option<&Value>) -> Vec<NormalizedExample> {
    let Some(Value::Seq(items)) = examples else {
        return Vec::new();
    };
    items
        .iter()
        .map(|example| NormalizedExample {
            title: example.get("title").map_or_default(Value::js_string),
            role: owned_str(example.get("role")),
            value: match example.get("value") {
                Some(Value::Str(text)) => text.clone(),
                Some(other) => json_stringify(other, Some(2)),
                None => String::new(),
            },
        })
        .collect()
}

/// `createFieldTableFromSchemaSource`.
pub fn create_field_table_from_schema_source(
    spec: &Value,
    id: &str,
    title: &str,
    schema: &Value,
) -> NormalizedFieldTable {
    NormalizedFieldTable {
        id: id.to_owned(),
        title: title.to_owned(),
        rows: schema_to_rows(Some(spec), schema),
    }
}

fn owned_str(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn create_message_table(
    spec: &Value,
    message: &Value,
    base_title: &str,
    id: &str,
) -> NormalizedFieldTable {
    let direction = message
        .get("direction")
        .and_then(Value::as_str)
        .filter(|d| !d.is_empty())
        .map_or_default(|d| format!(" ({d})"));
    let content_type = message
        .get("contentType")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map_or_default(|c| format!(" - {c}"));
    create_field_table_from_schema_source(
        spec,
        id,
        &format!("{base_title}{direction}{content_type}"),
        message.get("schema").unwrap_or(&NULL),
    )
}

fn schema_to_rows(spec: Option<&Value>, source: &Value) -> Vec<NormalizedFieldRow> {
    let schema = resolve_schema(spec, source);
    if let Some(fields) = object_fields(&schema) {
        return fields
            .iter()
            .flat_map(|(name, field)| flatten_field_rows(spec, name, field, 0))
            .collect();
    }
    vec![build_row(spec, "$", &schema, 0)]
}

/// The `fields` of an `object` schema, when it has a (truthy) `fields`.
fn object_fields(schema: &Value) -> Option<&IndexMap<String, Value>> {
    if schema.get("type").and_then(Value::as_str) != Some("object") {
        return None;
    }
    match schema.get("fields") {
        Some(Value::Map(fields)) => Some(fields),
        _ => None,
    }
}

fn flatten_field_rows(
    spec: Option<&Value>,
    path: &str,
    field: &Value,
    depth: u32,
) -> Vec<NormalizedFieldRow> {
    let mut rows = vec![build_row(spec, path, field, depth)];
    let resolved = resolve_schema(spec, field);
    if let Some(fields) = object_fields(&resolved) {
        for (name, nested) in fields {
            rows.extend(flatten_field_rows(
                spec,
                &format!("{path}.{name}"),
                nested,
                depth + 1,
            ));
        }
        return rows;
    }
    if resolved.get("type").and_then(Value::as_str) != Some("array") {
        return rows;
    }
    let Some(items) = resolved.get("items").filter(|i| !matches!(i, Value::Null)) else {
        return rows;
    };
    let item_schema = resolve_schema(spec, items);
    if let Some(fields) = object_fields(&item_schema) {
        for (name, nested) in fields {
            rows.extend(flatten_field_rows(
                spec,
                &format!("{path}[].{name}"),
                nested,
                depth + 1,
            ));
        }
    }
    rows
}

fn build_row(spec: Option<&Value>, path: &str, field: &Value, depth: u32) -> NormalizedFieldRow {
    let resolved = resolve_schema(spec, field);
    NormalizedFieldRow {
        path: path.to_owned(),
        type_name: display_type(spec, &resolved),
        required: matches!(resolved.get("required"), Some(Value::Bool(true))),
        example: resolved.get("example").map(format_primitive),
        description: owned_str(resolved.get("description")),
        enum_values: enum_values(&resolved),
        unit: owned_str(resolved.get("unit")),
        deprecated: matches!(resolved.get("deprecated"), Some(Value::Bool(true))).then_some(true),
        depth,
    }
}

/// `resolved.enum?.map(String).join(" | ")`.
fn enum_values(schema: &Value) -> Option<String> {
    match schema.get("enum") {
        Some(Value::Seq(items)) => Some(
            items
                .iter()
                .map(Value::js_string)
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        _ => None,
    }
}

fn display_type(spec: Option<&Value>, field: &Value) -> String {
    let resolved = resolve_schema(spec, field);
    let type_name = type_of(&resolved);
    if let Some(values) = enum_values(&resolved).filter(|_| {
        resolved
            .get("enum")
            .and_then(Value::as_seq)
            .is_some_and(|items| !items.is_empty())
    }) {
        return format!("{type_name}<{values}>");
    }
    if type_name == "array"
        && let Some(items) = resolved.get("items").filter(|i| !matches!(i, Value::Null))
    {
        return format!("array<{}>", schema_name_or_type(spec, items));
    }
    type_name
}

/// `titleFromRole`: `read-only` becomes `Read Only`.
fn title_from_role(role: Option<&str>, fallback: &str) -> String {
    match role {
        None | Some("") => fallback.to_owned(),
        Some(role) => role
            .split(|c: char| c == '-' || c == '_' || is_js_space(c))
            .filter(|part| !part.is_empty())
            .map(capitalize)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The `\s` class of JavaScript regular expressions.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// `charAt(0).toUpperCase() + slice(1)`.
pub fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Value {
        crate::parser::parse_spec(text, "t").unwrap()
    }

    #[test]
    fn titles_from_roles() {
        assert_eq!(
            title_from_role(Some("read-only_value x"), "M"),
            "Read Only Value X"
        );
        assert_eq!(title_from_role(None, "Message 2"), "Message 2");
        assert_eq!(title_from_role(Some("--"), "M"), "");
    }

    #[test]
    fn nested_fields_flatten_with_paths_and_depths() {
        let spec = parse(
            "components:\n  schemas:\n    Dev:\n      type: object\n      fields:\n        id: {type: string, required: true}\n        mode: {type: string, enum: [a, b, 3]}\nrequest: {}\n",
        );
        let schema = parse(
            "type: object\nfields:\n  list:\n    type: array\n    items: Dev\n  inner:\n    type: object\n    fields:\n      n: {type: integer, unit: ms, example: 5, deprecated: true}\n  devs:\n    type: array\n    items:\n      type: object\n      fields:\n        x: {type: string}\n",
        );
        let table = create_field_table_from_schema_source(&spec, "request", "Request", &schema);
        let rows: Vec<_> = table
            .rows
            .iter()
            .map(|r| (r.path.as_str(), r.type_name.as_str(), r.depth))
            .collect();
        assert_eq!(
            rows,
            [
                ("list", "array<Dev>", 0),
                ("list[].id", "string", 1),
                ("list[].mode", "string<a | b | 3>", 1),
                ("inner", "object", 0),
                ("inner.n", "integer", 1),
                ("devs", "array<object>", 0),
                ("devs[].x", "string", 1),
            ]
        );
        let n = &table.rows[4];
        assert_eq!(n.example.as_deref(), Some("5"));
        assert_eq!(n.unit.as_deref(), Some("ms"));
        assert_eq!(n.deprecated, Some(true));
    }

    #[test]
    fn enum_values_are_joined_and_shown_in_the_type() {
        let spec = parse("components: {schemas: {}}");
        let schema = parse("{type: string, enum: [a, b, 3], required: true}");
        let table = create_field_table_from_schema_source(&spec, "message", "M", &schema);
        assert_eq!(table.rows[0].path, "$");
        assert_eq!(table.rows[0].type_name, "string<a | b | 3>");
        assert_eq!(table.rows[0].enum_values.as_deref(), Some("a | b | 3"));
        assert!(table.rows[0].required);
    }

    #[test]
    fn unknown_schema_names_are_bare_types() {
        let spec = parse("components: {schemas: {}}");
        let table = create_field_table_from_schema_source(
            &spec,
            "response",
            "R",
            &Value::Str("Thing".into()),
        );
        assert_eq!(table.rows[0].type_name, "Thing");
    }

    #[test]
    fn non_string_examples_are_two_space_json() {
        let examples = parse("e: [{title: A, value: {a: [1, 2]}}, {title: B, value: text}]");
        let rows = normalize_examples(examples.get("e"));
        assert_eq!(rows[0].value, "{\n  \"a\": [\n    1,\n    2\n  ]\n}");
        assert_eq!(rows[1].value, "text");
    }
}
