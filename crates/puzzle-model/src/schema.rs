//! JSON Schemas (draft 2020-12), generated with schemars from the types the
//! loader reads.
//!
//! Conventions for domain and view types: `#[derive(Deserialize, JsonSchema)]`
//! with `#[serde(deny_unknown_fields, rename_all = "kebab-case")]`, so that the
//! schema rejects unknown keys (`additionalProperties: false`); optional keys
//! are `Option<T>` or carry `#[serde(default)]`; doc comments become
//! `description`s.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, schema_for};
use serde_json::{Map, Value, json};

use crate::SchemaKind;
use crate::source::{INDEX_FORMAT, IndexFile};

#[allow(clippy::expect_used, reason = "invariant: a schema is JSON")]
pub(crate) fn to_value(schema: Schema) -> Value {
    serde_json::to_value(schema).expect("a schema is JSON")
}

/// The schema of a model file read as `T`, with `format` pinned to `format`
/// and required.
pub(crate) fn file_schema<T: JsonSchema>(format: &str, title: &str) -> Value {
    let mut schema = to_value(schema_for!(T));
    schema["title"] = json!(title);
    schema["properties"]["format"] = json!({ "const": format });
    require(&mut schema, "format");
    schema
}

/// The schema of a view's arguments read as `T`, with `view` pinned to `name`
/// and required. Subschemas are inlined (no `$defs`), so that the `oneOf` of
/// every view cannot mix up two views' types of the same name.
pub(crate) fn view_schema<T: JsonSchema>(name: &str) -> Value {
    let generator = SchemaSettings::draft2020_12()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator();
    let mut schema = to_value(generator.into_root_schema_for::<T>());
    schema["title"] = json!(format!("model view `{name}`"));
    schema["properties"]["view"] = json!({ "const": name });
    require(&mut schema, "view");
    schema
}

fn require(schema: &mut Value, key: &str) {
    match schema.get_mut("required").and_then(Value::as_array_mut) {
        Some(list) => {
            if !list.iter().any(|v| v == key) {
                list.insert(0, json!(key));
            }
        }
        None => schema["required"] = json!([key]),
    }
}

/// `model/index.yaml`.
pub(crate) fn index_schema() -> Value {
    file_schema::<IndexFile>(INDEX_FORMAT, "Puzzle model index (model/index.yaml)")
}

/// `oneOf` the given schemas, with their `$defs` hoisted into the root so
/// that `#/$defs/...` references keep resolving.
pub(crate) fn one_of(title: &str, schemas: impl IntoIterator<Item = Value>) -> Value {
    let mut defs = Map::new();
    let mut branches = Vec::new();
    for mut schema in schemas {
        if let Some(object) = schema.as_object_mut() {
            object.remove("$schema");
            if let Some(Value::Object(found)) = object.remove("$defs") {
                for (name, def) in found {
                    defs.entry(name).or_insert(def);
                }
            }
        }
        branches.push(schema);
    }
    let mut out = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": title,
        "oneOf": branches,
    });
    if !defs.is_empty() {
        out["$defs"] = Value::Object(defs);
    }
    out
}

pub(crate) fn schema(kind: SchemaKind) -> Value {
    let domain =
        |name: &str| crate::domains::find(name).map_or(Value::Null, super::domains::Domain::schema);
    match kind {
        SchemaKind::Model => index_schema(),
        SchemaKind::Requirements => domain("requirements"),
        SchemaKind::Test => domain("test"),
        SchemaKind::Hardware => domain("hardware"),
        SchemaKind::Software => domain("software"),
        SchemaKind::Memory => domain("memory"),
        SchemaKind::Parameters => domain("parameters"),
        SchemaKind::Events => domain("events"),
        SchemaKind::Glossary => domain("glossary"),
        SchemaKind::Hazards => domain("hazards"),
        SchemaKind::Records => domain("records"),
        SchemaKind::Frame => crate::domains::protocol::frame_schema(),
        SchemaKind::View => crate::views::schema(),
        SchemaKind::Export => crate::export::schema(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_schema_compiles() {
        for kind in [
            SchemaKind::Model,
            SchemaKind::Requirements,
            SchemaKind::Test,
            SchemaKind::Hardware,
            SchemaKind::Software,
            SchemaKind::Memory,
            SchemaKind::Parameters,
            SchemaKind::Events,
            SchemaKind::Glossary,
            SchemaKind::Hazards,
            SchemaKind::Records,
            SchemaKind::Frame,
            SchemaKind::View,
            SchemaKind::Export,
        ] {
            let schema = schema(kind);
            assert!(schema.is_object(), "{kind:?}");
            assert!(jsonschema::draft202012::new(&schema).is_ok(), "{kind:?}");
        }
    }

    #[test]
    fn view_schema_selects_the_branch_by_view_name() {
        let validator = jsonschema::draft202012::new(&crate::views::schema()).unwrap();
        assert!(validator.is_valid(&json!({"view": "requirements", "group": "PWR"})));
        assert!(!validator.is_valid(&json!({"view": "requirements", "bogus": 1})));
        assert!(!validator.is_valid(&json!({"view": "no-such-view"})));
    }
}
