//! `puzzle-parameters/v1` (spec section 12): firmware parameters with their
//! range, enum values and storage.

use std::collections::HashMap;

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::Model;
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-parameters/v1";
pub(crate) const KIND: &str = "parameters.parameter";

/// A `puzzle-parameters/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ParametersFile {
    /// `puzzle-parameters/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    parameters: Vec<Parameter>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs after loading; the struct defines the schema"
)]
struct Parameter {
    id: String,
    title: String,
    #[serde(rename = "type")]
    type_name: ParameterType,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    default: Option<Value>,
    #[serde(default)]
    min: Option<Value>,
    #[serde(default)]
    max: Option<Value>,
    #[serde(default)]
    values: Vec<EnumValue>,
    #[serde(default)]
    storage: Option<Storage>,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    applies: Option<Applies>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(dead_code, reason = "the struct defines the schema")]
struct EnumValue {
    value: Value,
    meaning: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(dead_code, reason = "the struct defines the schema")]
struct Storage {
    kind: StorageKind,
    namespace: String,
    key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum ParameterType {
    Bool,
    Int,
    Uint,
    Float,
    String,
    Enum,
    Bytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum StorageKind {
    Nvs,
    Flash,
    Eeprom,
    Ram,
    Const,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum Access {
    R,
    Rw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum Applies {
    Immediate,
    Reboot,
    FactoryReset,
}

/// `display` of a JSON scalar for diagnostics: strings without quotes.
fn display(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Parameters;

impl Domain for Parameters {
    fn name(&self) -> &'static str {
        "parameters"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<ParametersFile>(
            FORMAT,
            "Puzzle parameters (puzzle-parameters/v1)",
        )
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: ParametersFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, parameter) in doc.parameters.iter().enumerate() {
            let pointer = format!("/parameters/{index}");
            if let Some(default) = &parameter.default {
                if let Some(number) = default.as_f64() {
                    if let Some(min_value) = parameter.min.as_ref()
                        && let Some(min) = min_value.as_f64()
                        && number < min
                    {
                        cx.error(
                            file,
                            &format!("{pointer}/default"),
                            codes::E_MODEL_PARAM_VALUE,
                            format!(
                                "default {} is below min {}",
                                display(default),
                                display(min_value)
                            ),
                        );
                    }
                    if let Some(max_value) = parameter.max.as_ref()
                        && let Some(max) = max_value.as_f64()
                        && number > max
                    {
                        cx.error(
                            file,
                            &format!("{pointer}/default"),
                            codes::E_MODEL_PARAM_VALUE,
                            format!(
                                "default {} is above max {}",
                                display(default),
                                display(max_value)
                            ),
                        );
                    }
                }
                if matches!(parameter.type_name, ParameterType::Enum)
                    && !parameter.values.iter().any(|entry| &entry.value == default)
                {
                    cx.error(
                        file,
                        &format!("{pointer}/default"),
                        codes::E_MODEL_PARAM_VALUE,
                        format!("enum default {} is not one of the values", display(default)),
                    );
                }
            }
            if let Some(storage) = &parameter.storage
                && storage.kind == StorageKind::Nvs
                && storage.key.chars().count() > 15
            {
                cx.error(
                    file,
                    &format!("{pointer}/storage/key"),
                    codes::E_MODEL_PARAM_KEY,
                    format!(
                        "nvs key `{}` is {} characters; the limit is 15",
                        storage.key,
                        storage.key.chars().count()
                    ),
                );
            }
            cx.add(
                file,
                Draft::new(&pointer, &parameter.id, KIND)
                    .title(Some(parameter.title.clone()))
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(parameter.variants.clone())
                    .links(parameter.links.as_ref()),
            );
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        let mut seen: HashMap<(String, String, String), String> = HashMap::new();
        for element in model.of_kind(KIND) {
            let Some(storage) = element.attrs.get("storage").and_then(Value::as_object) else {
                continue;
            };
            let kind = storage.get("kind").and_then(Value::as_str).unwrap_or("");
            let namespace = storage
                .get("namespace")
                .and_then(Value::as_str)
                .unwrap_or("");
            let key = storage.get("key").and_then(Value::as_str).unwrap_or("");
            if kind.is_empty() || key.is_empty() {
                continue;
            }
            let entry = (kind.to_owned(), namespace.to_owned(), key.to_owned());
            if let Some(first) = seen.get(&entry).cloned() {
                cx.error(
                    &element.id,
                    "/storage/key",
                    codes::E_MODEL_PARAM_KEY,
                    format!(
                        "storage key `{key}` (kind {kind}, namespace `{namespace}`) is already used by `{first}`"
                    ),
                );
            } else {
                seen.insert(entry, element.id.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn loads_elements_with_title_attrs_and_line() {
        let loaded = Ws::new(&["parameters.yaml"])
            .file(
                "model/parameters.yaml",
                "\
format: puzzle-parameters/v1
parameters:
  - id: report-interval
    title: Report interval
    type: uint
    unit: s
    default: 60
    min: 10
    max: 3600
    storage: {kind: nvs, namespace: gw, key: report_s}
    access: rw
    applies: immediate
",
            )
            .load()
            .unwrap();
        let element = loaded.model.element("report-interval").unwrap();
        assert_eq!(element.kind, "parameters.parameter");
        assert_eq!(element.title.as_deref(), Some("Report interval"));
        assert_eq!(element.source.line, 3);
        assert_eq!(element.attrs["type"], "uint");
        assert_eq!(element.attrs["default"], 60);
        assert!(element.attrs.get("id").is_none());
    }

    #[test]
    fn value_and_key_errors_are_reported_on_their_lines() {
        let errors = Ws::new(&["parameters.yaml"])
            .file(
                "model/parameters.yaml",
                "\
format: puzzle-parameters/v1
parameters:
  - id: low
    title: Low
    type: uint
    default: 1
    min: 10
    max: 20
    storage: {kind: nvs, namespace: gw, key: k1}
  - id: mode
    title: Mode
    type: enum
    default: 2
    values:
      - {value: 0, meaning: Off}
      - {value: 1, meaning: On}
    storage: {kind: nvs, namespace: gw, key: k2}
  - id: dup
    title: Dup
    type: int
    storage: {kind: nvs, namespace: gw, key: k1}
  - id: long
    title: Long
    type: string
    storage: {kind: nvs, namespace: gw, key: abcdefghijklmnop}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_PARAM_VALUE, 6),
                (codes::E_MODEL_PARAM_VALUE, 13),
                (codes::E_MODEL_PARAM_KEY, 25),
                (codes::E_MODEL_PARAM_KEY, 21),
            ]
        );
    }

    #[test]
    fn same_key_in_another_namespace_or_kind_is_allowed() {
        let loaded = Ws::new(&["parameters.yaml"])
            .file(
                "model/parameters.yaml",
                "\
format: puzzle-parameters/v1
parameters:
  - {id: a, title: A, type: int, storage: {kind: nvs, namespace: one, key: level}}
  - {id: b, title: B, type: int, storage: {kind: nvs, namespace: two, key: level}}
  - {id: c, title: C, type: int, storage: {kind: ram, namespace: one, key: level}}
",
            )
            .load()
            .unwrap();
        assert!(loaded.diagnostics.is_empty());
    }
}
