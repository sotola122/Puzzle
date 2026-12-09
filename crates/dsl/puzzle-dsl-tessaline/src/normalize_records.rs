// Ported from sotola122/Tessaline src/normalizer-records.ts (MIT, Copyright sotola122)
//
//! Property readers and value flattening shared by the normalisers.

use std::sync::LazyLock;

use regex::Regex;

use crate::model::KeyValueRow;
use crate::value::{Value, json_stringify};

/// `getRecordProperty`.
pub fn record_property<'a>(source: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    source?.get(key).filter(|value| value.is_record())
}

/// `getRecordArrayProperty`: the object elements of an array property.
pub fn record_array_property<'a>(source: Option<&'a Value>, key: &str) -> Vec<&'a Value> {
    match source.and_then(|s| s.get(key)) {
        Some(Value::Seq(items)) => items.iter().filter(|item| item.is_record()).collect(),
        _ => Vec::new(),
    }
}

/// `getStringProperty`.
pub fn string_property<'a>(source: Option<&'a Value>, key: &str) -> Option<&'a str> {
    source?.get(key)?.as_str()
}

/// `getStringArrayProperty`: the string elements of an array property.
pub fn string_array_property<'a>(source: Option<&'a Value>, key: &str) -> Vec<&'a str> {
    match source.and_then(|s| s.get(key)) {
        Some(Value::Seq(items)) => items.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// `flattenValueRows`: one row per leaf, keyed `prefix.a.b`; arrays become one
/// comma-joined row.
pub fn flatten_value_rows(value: Option<&Value>, prefix: &str) -> Vec<KeyValueRow> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Seq(items)) => vec![KeyValueRow {
            key: prefix.to_owned(),
            value: items
                .iter()
                .map(format_primitive)
                .collect::<Vec<_>>()
                .join(", "),
            code: Some(true),
        }],
        Some(Value::Map(entries)) => entries
            .iter()
            .flat_map(|(key, nested)| flatten_value_rows(Some(nested), &format!("{prefix}.{key}")))
            .collect(),
        Some(scalar) => {
            let text = format_primitive(scalar);
            let code = is_code_like(&text);
            vec![KeyValueRow {
                key: prefix.to_owned(),
                value: text,
                code: Some(code),
            }]
        }
    }
}

/// `formatPrimitive` (and `formatExampleValue`, which is the same function in
/// the original): scalars as `String(x)`, `null` as empty, containers as JSON.
pub fn format_primitive(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(_) | Value::Num(_) | Value::Str(_) => value.js_string(),
        container => json_stringify(container, None),
    }
}

static CODE_LIKE: LazyLock<Regex> = LazyLock::new(|| {
    puzzle_dsl_core::static_regex(
        r"^(https?:|wss?:|mqtts?:|s3:|/|0x[0-9a-fA-F]+|[A-Za-z0-9_.:-]+$)",
    )
});

/// `isCodeLike`: values that read as identifiers, URLs or hex numbers.
pub fn is_code_like(value: &str) -> bool {
    CODE_LIKE.is_match(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Value {
        crate::parser::parse_spec(text, "t").unwrap()
    }

    #[test]
    fn code_like_values() {
        // Only the last alternative is anchored at the end: a URL scheme or a
        // leading slash makes any continuation code-like.
        for text in [
            "https://x y",
            "/v1/a b",
            "0x1F",
            "abc_1.2",
            "mqtts:",
            "ws:a b",
        ] {
            assert!(is_code_like(text), "{text}");
        }
        assert!(!is_code_like("two words"));
        assert!(!is_code_like(""));
    }

    #[test]
    fn nested_values_flatten_to_dotted_keys() {
        let value = parse("a: {b: 1, c: [x, 2], d: 'hello world', e: null}");
        let rows = flatten_value_rows(value.get("a"), "bind");
        let flat: Vec<_> = rows
            .iter()
            .map(|r| (r.key.as_str(), r.value.as_str(), r.code))
            .collect();
        assert_eq!(
            flat,
            [
                ("bind.b", "1", Some(true)),
                ("bind.c", "x, 2", Some(true)),
                ("bind.d", "hello world", Some(false)),
            ]
        );
    }

    #[test]
    fn containers_inside_arrays_are_json() {
        let value = parse("a: [{x: 1}, [2]]");
        assert_eq!(
            flatten_value_rows(value.get("a"), "k")[0].value,
            "{\"x\":1}, [2]"
        );
    }
}
