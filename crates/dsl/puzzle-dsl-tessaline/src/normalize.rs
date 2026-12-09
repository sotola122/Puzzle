// Ported from sotola122/Tessaline src/normalizer.ts (MIT, Copyright sotola122)
//
//! Operation filtering and normalisation.

use crate::model::{Include, KeyValueRow, NormalizedErrorRow, NormalizedOperation, NormalizedSpec};
use crate::normalize_bindings::{
    normalize_address, normalize_binding_rows, normalize_delivery_rows, normalize_retry_rows,
};
use crate::normalize_ble::{normalize_ble_generic_tables, normalize_ble_message_tables};
use crate::normalize_schema::{
    normalize_examples, normalize_message_tables, normalize_parameter_tables,
    normalize_response_rows,
};
use crate::value::{Value, js_join, js_string_or_undefined};

/// `FilterOptions`: what selects operations before normalisation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Keep only the operation with this id.
    pub operation: Option<String>,
    /// Keep only operations with one of these ids (an empty list keeps all).
    pub include_operations: Option<Vec<String>>,
    pub include: Include,
}

/// `normalizeSpec` of the given (already filtered) operations of `spec`.
pub fn normalize_spec(spec: &Value, operations: &[&Value]) -> NormalizedSpec {
    NormalizedSpec {
        info: spec.get("info").cloned().unwrap_or(Value::Null),
        operations: operations
            .iter()
            .map(|operation| normalize_operation(spec, operation))
            .collect(),
    }
}

/// `filterOperations`: the operations of `spec` that pass `filter`.
pub fn filter_operations<'a>(spec: &'a Value, filter: &Filter) -> Vec<&'a Value> {
    crate::validate::operations(spec)
        .iter()
        .filter(|operation| matches_filter(operation, filter))
        .collect()
}

fn normalize_operation(spec: &Value, operation: &Value) -> NormalizedOperation {
    let text = |key: &str| operation.get(key).map_or_default(Value::js_string);
    let optional = |key: &str| {
        operation
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let mut message_tables = normalize_message_tables(spec, operation);
    message_tables.extend(normalize_ble_message_tables(spec, operation));
    NormalizedOperation {
        id: text("id"),
        title: text("title"),
        summary: optional("summary"),
        description: optional("description"),
        interface_type: text("interfaceType"),
        transport: text("transport"),
        pattern: text("pattern"),
        tags: tags_of(operation),
        address: normalize_address(operation),
        meta_rows: normalize_meta_rows(operation),
        binding_rows: normalize_binding_rows(operation),
        delivery_rows: normalize_delivery_rows(operation),
        retry_rows: normalize_retry_rows(operation),
        generic_tables: normalize_ble_generic_tables(spec, operation),
        parameter_tables: normalize_parameter_tables(operation),
        message_tables,
        response_rows: normalize_response_rows(spec, operation),
        error_rows: normalize_error_rows(operation),
        examples: normalize_examples(operation.get("examples")),
    }
}

fn tags_of(operation: &Value) -> Vec<String> {
    match operation.get("tags") {
        Some(Value::Seq(items)) => items.iter().map(Value::js_string).collect(),
        _ => Vec::new(),
    }
}

fn normalize_error_rows(operation: &Value) -> Vec<NormalizedErrorRow> {
    let Some(Value::Seq(errors)) = operation.get("errors") else {
        return Vec::new();
    };
    errors
        .iter()
        .map(|error| {
            let described = |key: &str| error.get(key).filter(|v| v.truthy());
            NormalizedErrorRow {
                code: js_string_or_undefined(error.get("code")),
                status: error.get("status").map(Value::js_string),
                retryable: error.get("retryable").cloned(),
                description: described("description")
                    .or_else(|| described("message"))
                    .map_or_default(Value::js_string),
            }
        })
        .collect()
}

fn normalize_meta_rows(operation: &Value) -> Vec<KeyValueRow> {
    let text = |key: &str| operation.get(key).map_or_default(Value::js_string);
    let code = |key: &str, value: String| KeyValueRow {
        key: key.to_owned(),
        value,
        code: Some(true),
    };
    let mut rows = vec![
        code("Operation ID", text("id")),
        code("Interface Type", text("interfaceType")),
        code("Transport", text("transport")),
        code("Pattern", text("pattern")),
    ];
    if let Some(auth) = operation.get("auth").filter(|a| a.truthy()) {
        let value = match auth {
            Value::Seq(items) => js_join(items, ", "),
            other => other.js_string(),
        };
        rows.push(code("Auth", value));
    }
    let tags = tags_of(operation);
    if !tags.is_empty() {
        rows.push(KeyValueRow {
            key: "Tags".to_owned(),
            value: tags.join(", "),
            code: None,
        });
    }
    if let Some(description) = operation.get("description").filter(|d| d.truthy()) {
        rows.push(KeyValueRow {
            key: "Description".to_owned(),
            value: description.js_string(),
            code: None,
        });
    }
    rows
}

fn non_empty(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|v| !v.is_empty())
}

fn matches_filter(operation: &Value, filter: &Filter) -> bool {
    let field = |key: &str| operation.get(key).and_then(Value::as_str);
    if let Some(wanted) = non_empty(filter.operation.as_ref())
        && field("id") != Some(wanted)
    {
        return false;
    }
    if let Some(ids) = filter
        .include_operations
        .as_ref()
        .filter(|ids| !ids.is_empty())
        && !field("id").is_some_and(|id| ids.iter().any(|wanted| wanted == id))
    {
        return false;
    }
    if let Some(wanted) = non_empty(filter.include.transport.as_ref())
        && field("transport") != Some(wanted)
    {
        return false;
    }
    if let Some(wanted) = non_empty(filter.include.interface_type.as_ref())
        && field("interfaceType") != Some(wanted)
    {
        return false;
    }
    if let Some(wanted) = non_empty(filter.include.pattern.as_ref())
        && field("pattern") != Some(wanted)
    {
        return false;
    }
    let Some(wanted_tags) = filter.include.tags.as_ref().filter(|t| !t.is_empty()) else {
        return true;
    };
    let tags = tags_of(operation);
    wanted_tags.iter().any(|tag| tags.contains(tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Value {
        crate::parser::parse_spec(
            "operations:\n  - {id: a, transport: http, interfaceType: api, pattern: stream, tags: [x, y]}\n  - {id: b, transport: mqtt, interfaceType: event, pattern: stream, tags: [y]}\n  - {id: c, transport: mqtt, interfaceType: event, pattern: callback}\n",
            "t",
        )
        .unwrap()
    }

    fn ids(spec: &Value, filter: &Filter) -> Vec<String> {
        filter_operations(spec, filter)
            .into_iter()
            .map(|o| o.get("id").unwrap().js_string())
            .collect()
    }

    #[test]
    fn filters_combine_and_empty_values_do_not_filter() {
        let spec = spec();
        assert_eq!(ids(&spec, &Filter::default()), ["a", "b", "c"]);
        let mqtt = Filter {
            include: Include {
                transport: Some("mqtt".into()),
                ..Include::default()
            },
            ..Filter::default()
        };
        assert_eq!(ids(&spec, &mqtt), ["b", "c"]);
        let tags = Filter {
            include: Include {
                tags: Some(vec!["x".into(), "y".into()]),
                ..Include::default()
            },
            ..Filter::default()
        };
        // Any tag matches at this stage (the renderer later requires all).
        assert_eq!(ids(&spec, &tags), ["a", "b"]);
        let one = Filter {
            operation: Some("c".into()),
            include_operations: Some(Vec::new()),
            ..Filter::default()
        };
        assert_eq!(ids(&spec, &one), ["c"]);
        let blank = Filter {
            operation: Some(String::new()),
            ..Filter::default()
        };
        assert_eq!(ids(&spec, &blank), ["a", "b", "c"]);
    }

    #[test]
    fn error_rows_prefer_description_and_stringify_codes() {
        let operation = crate::parser::parse_spec(
            "errors:\n  - {code: 42, status: 500, description: boom, message: m, retryable: true}\n  - {code: E, message: only message}\n  - {description: ''}\n",
            "t",
        )
        .unwrap();
        let rows = normalize_error_rows(&operation);
        assert_eq!(rows[0].code, "42");
        assert_eq!(rows[0].status.as_deref(), Some("500"));
        assert_eq!(rows[0].description, "boom");
        assert_eq!(rows[0].retryable, Some(Value::Bool(true)));
        assert_eq!(rows[1].description, "only message");
        assert_eq!(rows[2].code, "undefined");
        assert_eq!(rows[2].description, "");
    }

    #[test]
    fn meta_rows_include_auth_tags_and_description() {
        let operation = crate::parser::parse_spec(
            "id: a\ntitle: A\ninterfaceType: api\ntransport: http\npattern: stream\nauth: [jwt, mtls]\ntags: [x, y]\ndescription: hello\n",
            "t",
        )
        .unwrap();
        let rows: Vec<_> = normalize_meta_rows(&operation)
            .into_iter()
            .map(|r| (r.key, r.value, r.code))
            .collect();
        assert_eq!(rows[4], ("Auth".into(), "jwt, mtls".into(), Some(true)));
        assert_eq!(rows[5], ("Tags".into(), "x, y".into(), None));
        assert_eq!(rows[6], ("Description".into(), "hello".into(), None));
    }
}
