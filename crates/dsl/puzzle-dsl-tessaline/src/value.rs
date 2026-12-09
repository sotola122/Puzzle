// Ported from sotola122/Tessaline src/parser.ts, src/normalizer-records.ts (MIT, Copyright sotola122)
//
//! The dynamic value a spec is parsed into, and the JavaScript semantics the
//! original relies on when it walks that value.
//!
//! Tessaline reads YAML into plain JavaScript objects and never types them
//! beyond a few TypeScript interfaces. Everything it does with them is
//! `typeof`, truthiness, `String(x)`, `Object.entries` and `JSON.stringify`.
//! [`Value`] and the helpers here reproduce exactly those, so the validator and
//! the normaliser can be transcribed line by line.

use indexmap::IndexMap;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, Serializer};
use std::fmt;
use std::fmt::Write as _;

use puzzle_dsl_core::js_number;

/// A parsed YAML or JSON value. Numbers are `f64`, as in JavaScript.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Seq(Vec<Value>),
    /// Entries in the order `Object.entries` yields them: integer-like keys
    /// first in ascending order, then the others in insertion order.
    Map(IndexMap<String, Value>),
}

impl Value {
    /// `value[key]` for objects; `undefined` (`None`) for everything else.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(map) => map.get(key),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&IndexMap<String, Value>> {
        match self {
            Value::Map(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_seq(&self) -> Option<&[Value]> {
        match self {
            Value::Seq(items) => Some(items),
            _ => None,
        }
    }

    /// The `isRecord` guard: a non-null, non-array object.
    pub fn is_record(&self) -> bool {
        matches!(self, Value::Map(_))
    }

    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::Num(number) => *number != 0.0 && !number.is_nan(),
            Value::Str(text) => !text.is_empty(),
            Value::Seq(_) | Value::Map(_) => true,
        }
    }

    /// `String(value)`.
    pub fn js_string(&self) -> String {
        match self {
            Value::Null => "null".to_owned(),
            Value::Bool(flag) => flag.to_string(),
            Value::Num(number) => js_number(*number),
            Value::Str(text) => text.clone(),
            Value::Seq(items) => js_join(items, ","),
            Value::Map(_) => "[object Object]".to_owned(),
        }
    }

    /// Builds an object from pairs in source order, applying the
    /// integer-keys-first rule of `Object.entries`.
    pub fn map_from_pairs(pairs: Vec<(String, Value)>) -> Value {
        Value::Map(ordered_entries(pairs))
    }
}

/// `String(value)` where an absent property is `undefined`.
pub fn js_string_or_undefined(value: Option<&Value>) -> String {
    value.map_or_else(|| "undefined".to_owned(), Value::js_string)
}

/// `Array.prototype.join`: `null` elements become empty strings.
pub fn js_join(items: &[Value], separator: &str) -> String {
    let mut out = String::new();
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push_str(separator);
        }
        if !matches!(item, Value::Null) {
            out.push_str(&item.js_string());
        }
    }
    out
}

/// `String.prototype.trim`: the JavaScript white space and line terminator
/// set, which differs from `char::is_whitespace` at U+0085 and U+FEFF.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

fn is_js_whitespace(c: char) -> bool {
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

/// An array index key in the sense of ECMAScript: a canonical decimal integer
/// below 2^32 - 1.
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty() || key.len() > 10 || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse::<u64>()
        .ok()
        .filter(|n| *n < u64::from(u32::MAX))
        .map(|n| n as u32)
}

fn ordered_entries(pairs: Vec<(String, Value)>) -> IndexMap<String, Value> {
    let (mut indexed, named): (Vec<_>, Vec<_>) = pairs
        .into_iter()
        .partition(|(key, _)| array_index(key).is_some());
    indexed.sort_by_key(|(key, _)| array_index(key));
    indexed.into_iter().chain(named).collect()
}

// ---------------------------------------------------------------------------
// JSON.stringify
// ---------------------------------------------------------------------------

/// `JSON.stringify(value)` (`indent` `None`) or `JSON.stringify(value, null, n)`.
pub fn json_stringify(value: &Value, indent: Option<usize>) -> String {
    let mut out = String::new();
    write_json(value, indent, 0, &mut out);
    out
}

fn write_json(value: &Value, indent: Option<usize>, depth: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Num(number) if number.is_finite() => out.push_str(&js_number(*number)),
        Value::Num(_) => out.push_str("null"),
        Value::Str(text) => write_json_string(text, out),
        Value::Seq(items) if items.is_empty() => out.push_str("[]"),
        Value::Map(map) if map.is_empty() => out.push_str("{}"),
        Value::Seq(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                break_line(indent, depth + 1, out);
                write_json(item, indent, depth + 1, out);
            }
            break_line(indent, depth, out);
            out.push(']');
        }
        Value::Map(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                break_line(indent, depth + 1, out);
                write_json_string(key, out);
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                write_json(item, indent, depth + 1, out);
            }
            break_line(indent, depth, out);
            out.push('}');
        }
    }
}

fn break_line(indent: Option<usize>, depth: usize, out: &mut String) {
    if let Some(width) = indent {
        out.push('\n');
        out.push_str(&" ".repeat(width * depth));
    }
}

fn write_json_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// serde
// ---------------------------------------------------------------------------

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(ValueVisitor)
    }
}

struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        Value::deserialize(deserializer)
    }

    fn visit_bool<E: de::Error>(self, flag: bool) -> Result<Value, E> {
        Ok(Value::Bool(flag))
    }

    fn visit_i64<E: de::Error>(self, number: i64) -> Result<Value, E> {
        Ok(Value::Num(number as f64))
    }

    fn visit_u64<E: de::Error>(self, number: u64) -> Result<Value, E> {
        Ok(Value::Num(number as f64))
    }

    fn visit_i128<E: de::Error>(self, number: i128) -> Result<Value, E> {
        Ok(Value::Num(number as f64))
    }

    fn visit_u128<E: de::Error>(self, number: u128) -> Result<Value, E> {
        Ok(Value::Num(number as f64))
    }

    fn visit_f64<E: de::Error>(self, number: f64) -> Result<Value, E> {
        Ok(Value::Num(number))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Value, E> {
        Ok(Value::Str(text.to_owned()))
    }

    fn visit_string<E: de::Error>(self, text: String) -> Result<Value, E> {
        Ok(Value::Str(text))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(item) = seq.next_element::<Value>()? {
            items.push(item);
        }
        Ok(Value::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut pairs: Vec<(String, Value)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while let Some(key) = access.next_key::<Value>()? {
            let key = match key {
                Value::Seq(_) | Value::Map(_) => {
                    return Err(de::Error::custom("Map keys must be scalars"));
                }
                scalar => scalar.js_string(),
            };
            if !seen.insert(key.clone()) {
                return Err(de::Error::custom("Map keys must be unique"));
            }
            pairs.push((key, access.next_value::<Value>()?));
        }
        Ok(Value::map_from_pairs(pairs))
    }
}

/// The `serde_json` form of a value, as the goldens record it: integers
/// without a fraction, `undefined` already absent.
pub fn to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(flag) => serde_json::Value::Bool(*flag),
        Value::Num(number) => number_to_json(*number),
        Value::Str(text) => serde_json::Value::String(text.clone()),
        Value::Seq(items) => serde_json::Value::Array(items.iter().map(to_json).collect()),
        Value::Map(map) => serde_json::Value::Object(
            map.iter()
                .map(|(key, item)| (key.clone(), to_json(item)))
                .collect(),
        ),
    }
}

fn number_to_json(number: f64) -> serde_json::Value {
    if number.is_finite() && number.fract() == 0.0 && number.abs() < 9.0e15 {
        serde_json::Value::from(number as i64)
    } else {
        serde_json::Number::from_f64(number)
            .map_or(serde_json::Value::Null, serde_json::Value::Number)
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        to_json(self).serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Value {
        serde_saphyr::from_str(text).unwrap()
    }

    #[test]
    fn integer_keys_come_first_in_ascending_order() {
        let value = parse("{ b: 1, '404': 2, a: 3, 200: 4, '01': 5 }");
        let keys: Vec<_> = value.as_map().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["200", "404", "b", "a", "01"]);
    }

    #[test]
    fn truthiness_and_string_conversion_follow_javascript() {
        assert!(!Value::Str(String::new()).truthy());
        assert!(!Value::Num(0.0).truthy());
        assert!(Value::Seq(Vec::new()).truthy());
        assert_eq!(
            parse("[1, null, 'a', 2.5, true]").js_string(),
            "1,,a,2.5,true"
        );
        assert_eq!(parse("{a: 1}").js_string(), "[object Object]");
    }

    #[test]
    fn json_stringify_matches_the_two_space_format() {
        let value = parse("{a: [1, {b: null}], c: [], d: {}, e: 'x\"y\\n'}");
        assert_eq!(
            json_stringify(&value, Some(2)),
            "{\n  \"a\": [\n    1,\n    {\n      \"b\": null\n    }\n  ],\n  \"c\": [],\n  \"d\": {},\n  \"e\": \"x\\\"y\\\\n\"\n}"
        );
        assert_eq!(json_stringify(&parse("{a: [1, 2]}"), None), "{\"a\":[1,2]}");
    }

    #[test]
    fn trim_uses_the_javascript_white_space_set() {
        assert_eq!(js_trim("\u{feff} a \u{3000}"), "a");
        assert_eq!(js_trim("\u{85}a"), "\u{85}a");
    }

    #[test]
    fn duplicate_keys_are_an_error() {
        assert!(serde_saphyr::from_str::<Value>("a: 1\na: 2").is_err());
    }
}
