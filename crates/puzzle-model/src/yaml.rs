//! YAML reading: strict options, a position for every node, removal of `x-`
//! keys and JSON Schema checks.
//!
//! Positions come from `serde_saphyr::Spanned`. The YAML deserializer hands a
//! fresh `YamlDeserializer` to every sequence element, map key and map value
//! (`de/deserializer.rs`, `SeqAccess::next_element_seed` and
//! `MapAccess::next_key_seed`/`next_value_seed`), and that deserializer answers
//! the `__yaml_spanned` newtype at any depth (`deserialize_newtype_struct`), so
//! a recursive value type whose children are `Spanned<Node>` records the
//! position of every node, keys included.

use std::collections::HashMap;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use serde_saphyr::{
    DuplicateKeyPolicy, Location, MergeKeyPolicy, NonFiniteFloatPolicy, Options, Spanned,
};

/// The options of every YAML read: the same as the Tessaline parser. Only
/// `true`/`false` are booleans, `<<` is an ordinary key, duplicate keys are an
/// error. JSON is read by the same parser because it is YAML.
pub(crate) fn options() -> Options {
    let mut options = Options::default();
    options.duplicate_keys = DuplicateKeyPolicy::Error;
    options.merge_keys = MergeKeyPolicy::AsOrdinary;
    options.strict_booleans = true;
    options.with_snippet = false;
    options.non_finite_float_policy = NonFiniteFloatPolicy::PassThrough;
    options
}

/// A 1-based line and column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pos {
    pub(crate) line: u32,
    pub(crate) column: u32,
}

impl Pos {
    pub(crate) const START: Pos = Pos { line: 1, column: 1 };

    fn of(location: Location) -> Option<Pos> {
        let line = u32::try_from(location.line()).ok()?;
        let column = u32::try_from(location.column()).ok()?;
        (line > 0).then_some(Pos {
            line,
            column: column.max(1),
        })
    }
}

/// Positions of the nodes of one YAML document, by JSON Pointer
/// (RFC 6901: `/requirements/0/id`; the root is `""`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Positions {
    values: HashMap<String, Pos>,
    keys: HashMap<String, Pos>,
    order: HashMap<String, Vec<String>>,
}

impl Positions {
    /// The position of the value at `pointer`.
    #[allow(dead_code, reason = "extension point for the domain slices")]
    pub(crate) fn value(&self, pointer: &str) -> Option<Pos> {
        self.values.get(pointer).copied()
    }

    /// The position of the key whose value is at `pointer`.
    pub(crate) fn key(&self, pointer: &str) -> Option<Pos> {
        self.keys.get(pointer).copied()
    }

    /// The position of `pointer`, else of its nearest ancestor that has one,
    /// else line 1 column 1.
    pub(crate) fn nearest(&self, pointer: &str) -> Pos {
        let mut current = pointer;
        loop {
            if let Some(pos) = self.values.get(current) {
                return *pos;
            }
            match current.rfind('/') {
                Some(cut) => current = &current[..cut],
                None => return Pos::START,
            }
        }
    }

    /// The keys of the mapping at `pointer` in the order they are written.
    /// `serde_json::Map` sorts its keys; use this where the YAML order matters.
    pub(crate) fn keys_in_order(&self, pointer: &str) -> &[String] {
        self.order.get(pointer).map_or(&[], Vec::as_slice)
    }
}

/// `pointer` extended by one segment, escaped as RFC 6901 requires.
pub(crate) fn child(pointer: &str, segment: &str) -> String {
    let mut out = String::with_capacity(pointer.len() + segment.len() + 1);
    out.push_str(pointer);
    out.push('/');
    for c in segment.chars() {
        match c {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            c => out.push(c),
        }
    }
    out
}

/// The parent of a non-root pointer.
pub(crate) fn parent(pointer: &str) -> Option<&str> {
    pointer.rfind('/').map(|cut| &pointer[..cut])
}

/// A parsed document: its JSON value and the position of every node.
#[derive(Debug, Clone)]
pub(crate) struct Parsed {
    pub(crate) value: Value,
    pub(crate) positions: Positions,
}

/// A syntax error, with the position the parser reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseError {
    pub(crate) message: String,
    pub(crate) pos: Option<Pos>,
}

pub(crate) fn parse(text: &str) -> Result<Parsed, ParseError> {
    let mut positions = Positions::default();
    if text.trim().is_empty() {
        return Ok(Parsed {
            value: Value::Null,
            positions,
        });
    }
    let root =
        serde_saphyr::from_str_with_options::<Spanned<Node>>(text, options()).map_err(|error| {
            ParseError {
                message: error.to_string(),
                pos: error.location().and_then(Pos::of),
            }
        })?;
    let mut pointer = String::new();
    let value = convert(root, &mut pointer, &mut positions)?;
    Ok(Parsed { value, positions })
}

fn convert(
    node: Spanned<Node>,
    pointer: &mut String,
    positions: &mut Positions,
) -> Result<Value, ParseError> {
    let pos = Pos::of(node.referenced).or_else(|| Pos::of(node.defined));
    if let Some(pos) = pos {
        positions.values.insert(pointer.clone(), pos);
    }
    Ok(match node.value {
        Node::Null => Value::Null,
        Node::Bool(flag) => Value::Bool(flag),
        Node::Int(n) => Value::from(n),
        Node::Uint(n) => Value::from(n),
        Node::Float(n) => {
            Number::from_f64(n).map_or_else(|| Value::String(n.to_string()), Value::Number)
        }
        Node::Str(text) => Value::String(text),
        Node::Seq(items) => {
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.into_iter().enumerate() {
                let mark = pointer.len();
                pointer.push('/');
                pointer.push_str(&index.to_string());
                out.push(convert(item, pointer, positions)?);
                pointer.truncate(mark);
            }
            Value::Array(out)
        }
        Node::Map(entries) => {
            let mut out = Map::new();
            let mut order = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                let key_pos = Pos::of(key.referenced).or_else(|| Pos::of(key.defined));
                let name = match key.value {
                    Node::Str(text) => text,
                    Node::Int(n) => n.to_string(),
                    Node::Uint(n) => n.to_string(),
                    Node::Float(n) => n.to_string(),
                    Node::Bool(flag) => flag.to_string(),
                    Node::Null => "null".to_owned(),
                    Node::Seq(_) | Node::Map(_) => {
                        return Err(ParseError {
                            message: "a mapping key must be a scalar".to_owned(),
                            pos: key_pos,
                        });
                    }
                };
                let child_pointer = child(pointer, &name);
                if let Some(pos) = key_pos {
                    positions.keys.insert(child_pointer.clone(), pos);
                }
                let mark = pointer.len();
                pointer.clear();
                pointer.push_str(&child_pointer);
                let converted = convert(value, pointer, positions)?;
                pointer.truncate(mark);
                order.push(name.clone());
                out.insert(name, converted);
            }
            positions.order.insert(pointer.clone(), order);
            Value::Object(out)
        }
    })
}

/// Removes every key starting with `x-` at every depth. The removed keys are
/// returned by the pointer of the mapping that held them.
pub(crate) fn strip_extensions(value: &mut Value) -> HashMap<String, Map<String, Value>> {
    let mut out = HashMap::new();
    let mut pointer = String::new();
    strip(value, &mut pointer, &mut out);
    out
}

fn strip(value: &mut Value, pointer: &mut String, out: &mut HashMap<String, Map<String, Value>>) {
    match value {
        Value::Object(map) => {
            let names: Vec<String> = map
                .keys()
                .filter(|k| k.starts_with("x-"))
                .cloned()
                .collect();
            if !names.is_empty() {
                let mut removed = Map::new();
                for name in names {
                    if let Some(v) = map.remove(&name) {
                        removed.insert(name, v);
                    }
                }
                out.insert(pointer.clone(), removed);
            }
            for (key, item) in map.iter_mut() {
                let mark = pointer.len();
                let next = child(pointer, key);
                pointer.clear();
                pointer.push_str(&next);
                strip(item, pointer, out);
                pointer.truncate(mark);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                let mark = pointer.len();
                pointer.push('/');
                pointer.push_str(&index.to_string());
                strip(item, pointer, out);
                pointer.truncate(mark);
            }
        }
        _ => {}
    }
}

/// A compiled JSON Schema (draft 2020-12).
#[allow(
    clippy::expect_used,
    reason = "invariant: the schemas Puzzle generates are valid"
)]
pub(crate) fn validator(schema: &Value) -> jsonschema::Validator {
    jsonschema::draft202012::new(schema).expect("a generated schema compiles")
}

/// A schema violation: the message (with the instance path) and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Violation {
    pub(crate) message: String,
    pub(crate) pos: Pos,
}

/// Every violation of `value` against `validator`. An unexpected key is placed
/// on the key; anything else on the value at the instance path (or its nearest
/// positioned ancestor).
pub(crate) fn violations(
    validator: &jsonschema::Validator,
    value: &Value,
    positions: &Positions,
) -> Vec<Violation> {
    validator
        .iter_errors(value)
        .map(|error| {
            let path = error.instance_path().as_str().to_owned();
            let pos = match error.kind() {
                jsonschema::error::ValidationErrorKind::AdditionalProperties { unexpected } => {
                    unexpected
                        .first()
                        .and_then(|key| positions.key(&child(&path, key)))
                        .unwrap_or_else(|| positions.nearest(&path))
                }
                _ => positions.nearest(&path),
            };
            let shown = if path.is_empty() { "/" } else { path.as_str() };
            Violation {
                message: format!("{shown}: {error}"),
                pos,
            }
        })
        .collect()
}

/// A YAML node with the position of every child.
enum Node {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    Str(String),
    Seq(Vec<Spanned<Node>>),
    Map(Vec<(Spanned<Node>, Spanned<Node>)>),
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Node, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        Node::deserialize(deserializer)
    }

    fn visit_bool<E: de::Error>(self, flag: bool) -> Result<Node, E> {
        Ok(Node::Bool(flag))
    }

    fn visit_i64<E: de::Error>(self, number: i64) -> Result<Node, E> {
        Ok(Node::Int(number))
    }

    fn visit_u64<E: de::Error>(self, number: u64) -> Result<Node, E> {
        Ok(Node::Uint(number))
    }

    fn visit_i128<E: de::Error>(self, number: i128) -> Result<Node, E> {
        Ok(i64::try_from(number).map_or(Node::Float(number as f64), Node::Int))
    }

    fn visit_u128<E: de::Error>(self, number: u128) -> Result<Node, E> {
        Ok(u64::try_from(number).map_or(Node::Float(number as f64), Node::Uint))
    }

    fn visit_f64<E: de::Error>(self, number: f64) -> Result<Node, E> {
        Ok(Node::Float(number))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Node, E> {
        Ok(Node::Str(text.to_owned()))
    }

    fn visit_string<E: de::Error>(self, text: String) -> Result<Node, E> {
        Ok(Node::Str(text))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(item) = seq.next_element::<Spanned<Node>>()? {
            items.push(item);
        }
        Ok(Node::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Node, A::Error> {
        let mut entries = Vec::with_capacity(access.size_hint().unwrap_or(0));
        while let Some(key) = access.next_key::<Spanned<Node>>()? {
            let value = access.next_value::<Spanned<Node>>()?;
            entries.push((key, value));
        }
        Ok(Node::Map(entries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_nodes_have_positions() {
        let parsed = parse("a: 1\nlist:\n  - id: X\n    title: T\n  - id: Y\n").unwrap();
        assert_eq!(
            parsed.positions.value("/a"),
            Some(Pos { line: 1, column: 4 })
        );
        assert_eq!(
            parsed.positions.value("/list/0/title").map(|p| p.line),
            Some(4)
        );
        assert_eq!(parsed.positions.value("/list/1").map(|p| p.line), Some(5));
        assert_eq!(parsed.positions.key("/list/1/id").map(|p| p.line), Some(5));
        assert_eq!(parsed.positions.nearest("/list/1/missing/deeper").line, 5);
    }

    #[test]
    fn keys_keep_their_written_order() {
        let parsed = parse("b: 1\na: 2\nc: 3\n").unwrap();
        assert_eq!(parsed.positions.keys_in_order(""), ["b", "a", "c"]);
    }

    #[test]
    fn duplicate_keys_are_a_syntax_error_with_a_line() {
        let error = parse("a: 1\na: 2\n").unwrap_err();
        assert_eq!(error.pos.map(|p| p.line), Some(2));
    }

    #[test]
    fn only_true_and_false_are_booleans() {
        let parsed = parse("a: yes\nb: true\n").unwrap();
        assert_eq!(parsed.value["a"], Value::from("yes"));
        assert_eq!(parsed.value["b"], Value::Bool(true));
    }

    #[test]
    fn extensions_are_removed_at_every_depth() {
        let mut parsed =
            parse("x-top: 1\nitems:\n  - id: A\n    x-note: hi\n    sub: {x-deep: 2, keep: 3}\n")
                .unwrap();
        let removed = strip_extensions(&mut parsed.value);
        assert_eq!(removed[""]["x-top"], Value::from(1));
        assert_eq!(removed["/items/0"]["x-note"], Value::from("hi"));
        assert_eq!(removed["/items/0/sub"]["x-deep"], Value::from(2));
        assert_eq!(
            parsed.value["items"][0]["sub"],
            serde_json::json!({"keep": 3})
        );
        assert!(parsed.value.get("x-top").is_none());
    }

    #[test]
    fn pointers_escape_slash_and_tilde() {
        assert_eq!(child("/paths", "/sensors/{id}"), "/paths/~1sensors~1{id}");
        assert_eq!(child("", "a~b"), "/a~0b");
    }

    #[test]
    fn violations_carry_the_instance_path_and_the_key_line() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {"items": {"type": "array", "items": {
                "type": "object",
                "properties": {"id": {"type": "string"}},
                "additionalProperties": false
            }}}
        });
        let parsed = parse("items:\n  - id: 3\n  - id: B\n    extra: 1\n").unwrap();
        let found = violations(&validator(&schema), &parsed.value, &parsed.positions);
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .any(|v| v.message.starts_with("/items/0/id: ") && v.pos.line == 2)
        );
        assert!(
            found
                .iter()
                .any(|v| v.message.starts_with("/items/1: ") && v.pos.line == 4)
        );
    }
}
