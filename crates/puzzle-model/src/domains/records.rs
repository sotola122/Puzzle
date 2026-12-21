//! `puzzle-records/v1` (spec section 12): user-defined kinds and records.
//!
//! Step 3 (`load`) adds one element per record, of kind `records.<kind>` and
//! with the record's fields as `attrs`. Kinds may be defined in any records
//! file, so validation runs in `check` against the kind definitions of every
//! loaded records file; refs become `relates-to` links queued through
//! `CheckCx::add_link`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use puzzle_diag::{Diagnostic, codes, slash_path};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Element, Model, Rel};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-records/v1";

/// A `puzzle-records/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RecordsFile {
    /// `puzzle-records/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    kinds: Vec<KindDef>,
    #[serde(default)]
    records: Vec<Record>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct KindDef {
    id: String,
    /// A human-readable title for the kind.
    #[serde(default)]
    #[allow(
        dead_code,
        reason = "documentation only; no element is made for a kind"
    )]
    title: Option<String>,
    #[serde(default)]
    fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct FieldDef {
    id: String,
    /// `string`, `integer`, `number`, `boolean`, `enum`, `ref` or `list`.
    #[serde(rename = "type")]
    kind: FieldType,
    #[serde(default)]
    required: bool,
    /// The allowed values of an `enum` field.
    #[serde(default)]
    values: Option<Vec<Value>>,
    /// The element kind a `ref` field must point at.
    #[serde(default)]
    ref_kind: Option<String>,
    /// The item type of a `list` field.
    #[serde(default)]
    items: Option<FieldType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum FieldType {
    String,
    Integer,
    Number,
    Boolean,
    Enum,
    Ref,
    List,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
struct Record {
    /// A kind of the records files.
    kind: String,
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
    /// The fields of the record.
    #[serde(flatten)]
    fields: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Records;

impl Domain for Records {
    fn name(&self) -> &'static str {
        "records"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<RecordsFile>(FORMAT, "Puzzle records (puzzle-records/v1)")
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: RecordsFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, record) in doc.records.into_iter().enumerate() {
            let pointer = format!("/records/{index}");
            let Record {
                kind,
                id,
                title,
                variants,
                links,
                fields,
            } = record;
            let attrs = Value::Object(fields.into_iter().collect::<Map<String, Value>>());
            cx.add(
                file,
                Draft::new(&pointer, id, format!("records.{kind}"))
                    .title(title)
                    .attrs(attrs)
                    .variants(variants)
                    .links(links.as_ref()),
            );
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        #[derive(Clone)]
        struct KindInfo {
            def: KindDef,
            rel: PathBuf,
            line: u32,
        }

        let mut kinds: HashMap<String, KindInfo> = HashMap::new();
        let mut records_files: HashSet<PathBuf> = HashSet::new();
        let sources = cx.sources().to_vec();
        for source in &sources {
            if source.value.get("format").and_then(Value::as_str) != Some(FORMAT) {
                continue;
            }
            records_files.insert(source.rel.clone());
            let doc: RecordsFile = match serde_json::from_value(source.value.clone()) {
                Ok(doc) => doc,
                Err(_) => continue,
            };
            for (index, kind) in doc.kinds.iter().enumerate() {
                let pointer = format!("/kinds/{index}/id");
                let span = cx.span_in_file(&source.rel, &pointer);
                if let Some(first) = kinds.get(&kind.id) {
                    let mut diagnostic = Diagnostic::new(
                        codes::E_MODEL_ID_DUPLICATE,
                        format!("kind `{}` is already defined", kind.id),
                    )
                    .with_hint(format!(
                        "first defined at {}:{}",
                        slash_path(&first.rel),
                        first.line
                    ));
                    if let Some(span) = span {
                        diagnostic = diagnostic.with_span(span);
                    }
                    cx.push(diagnostic);
                } else {
                    kinds.insert(
                        kind.id.clone(),
                        KindInfo {
                            def: kind.clone(),
                            rel: source.rel.clone(),
                            line: span.map_or(1, |span| span.line),
                        },
                    );
                }
            }
        }

        for element in model.elements() {
            let Some(kind_id) = element.kind.strip_prefix("records.") else {
                continue;
            };
            if !records_files.contains(&element.source.file) {
                continue;
            }
            let Some(info) = kinds.get(kind_id) else {
                cx.error(
                    &element.id,
                    "/kind",
                    codes::E_MODEL_RECORD,
                    format!("unknown kind `{kind_id}`"),
                );
                continue;
            };
            let empty = Map::new();
            let fields = element.attrs.as_object().unwrap_or(&empty);
            let defined: HashSet<&str> = info
                .def
                .fields
                .iter()
                .map(|field| field.id.as_str())
                .collect();
            for key in fields.keys() {
                if !defined.contains(key.as_str()) {
                    cx.error(
                        &element.id,
                        &crate::yaml::child("", key),
                        codes::E_MODEL_RECORD,
                        format!("kind `{kind_id}` has no field `{key}`"),
                    );
                }
            }
            for field in &info.def.fields {
                match fields.get(&field.id) {
                    None => {
                        if field.required {
                            cx.error(
                                &element.id,
                                "",
                                codes::E_MODEL_RECORD,
                                format!("missing required field `{}`", field.id),
                            );
                        }
                    }
                    Some(value) => {
                        let pointer = crate::yaml::child("", &field.id);
                        validate_value(model, cx, element, field, field.kind, value, &pointer);
                    }
                }
            }
        }
    }
}

fn type_error(
    cx: &mut CheckCx<'_>,
    element: &Element,
    field: &FieldDef,
    pointer: &str,
    expected: &str,
) {
    cx.error(
        &element.id,
        pointer,
        codes::E_MODEL_RECORD,
        format!("field `{}` must be {expected}", field.id),
    );
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn validate_value(
    model: &Model,
    cx: &mut CheckCx<'_>,
    element: &Element,
    field: &FieldDef,
    kind: FieldType,
    value: &Value,
    pointer: &str,
) {
    match kind {
        FieldType::String => {
            if !value.is_string() {
                type_error(cx, element, field, pointer, "a string");
            }
        }
        FieldType::Integer => {
            let integer =
                matches!(value, Value::Number(number) if number.is_i64() || number.is_u64());
            if !integer {
                type_error(cx, element, field, pointer, "an integer");
            }
        }
        FieldType::Number => {
            if !value.is_number() {
                type_error(cx, element, field, pointer, "a number");
            }
        }
        FieldType::Boolean => {
            if !value.is_boolean() {
                type_error(cx, element, field, pointer, "a boolean");
            }
        }
        FieldType::Enum => {
            let allowed = field.values.as_deref().unwrap_or(&[]);
            if !allowed.iter().any(|allowed| allowed == value) {
                let listed = if allowed.is_empty() {
                    "no value".to_owned()
                } else {
                    allowed
                        .iter()
                        .map(value_text)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                cx.error(
                    &element.id,
                    pointer,
                    codes::E_MODEL_RECORD,
                    format!(
                        "field `{}` has value `{}`, not one of: {listed}",
                        field.id,
                        value_text(value)
                    ),
                );
            }
        }
        FieldType::Ref => {
            let Some(target) = value.as_str() else {
                type_error(cx, element, field, pointer, "a reference id");
                return;
            };
            match model.element(target) {
                None => cx.error(
                    &element.id,
                    pointer,
                    codes::E_MODEL_LINK_UNKNOWN,
                    format!("`relates-to` link to unknown id `{target}`"),
                ),
                Some(found) => {
                    if let Some(ref_kind) = field.ref_kind.as_deref()
                        && found.kind != ref_kind
                    {
                        cx.error(
                            &element.id,
                            pointer,
                            codes::E_MODEL_LINK_KIND,
                            format!(
                                "ref `{target}` must be a {ref_kind}; `{target}` is a {}",
                                found.kind
                            ),
                        );
                    }
                }
            }
            cx.add_link(&element.id, Rel::RelatesTo, target);
        }
        FieldType::List => {
            let Some(items) = value.as_array() else {
                type_error(cx, element, field, pointer, "a list");
                return;
            };
            match field.items {
                None => cx.error(
                    &element.id,
                    pointer,
                    codes::E_MODEL_RECORD,
                    format!("list field `{}` has no items type", field.id),
                ),
                Some(item_kind) => {
                    for (index, item) in items.iter().enumerate() {
                        let child = crate::yaml::child(pointer, &index.to_string());
                        validate_value(model, cx, element, field, item_kind, item, &child);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines, view};
    use puzzle_diag::codes;

    const RECORDS: &str = "\
format: puzzle-records/v1
kinds:
  - id: timer
    title: Timer
    fields:
      - {id: channel, type: string, required: true}
      - {id: mode, type: enum, values: [oneshot, periodic]}
      - {id: owner, type: ref, ref-kind: software.task}
      - {id: period-us, type: integer}
records:
  - kind: timer
    id: TMR0
    title: Sensor sampling timer
    channel: \"0\"
    mode: periodic
    owner: sensor-task
    period-us: 1000000
";

    #[test]
    fn records_become_elements_with_field_attrs_and_relates_to_links() {
        let loaded = Ws::new(&["records.yaml"])
            .file("model/records.yaml", RECORDS)
            .with_element("sensor-task", "software.task", &[])
            .load()
            .unwrap();
        let element = loaded.model.element("TMR0").unwrap();
        assert_eq!(element.kind, "records.timer");
        assert_eq!(element.title.as_deref(), Some("Sensor sampling timer"));
        assert_eq!(element.attrs["channel"], "0");
        assert_eq!(element.attrs["mode"], "periodic");
        assert_eq!(element.attrs["owner"], "sensor-task");
        assert_eq!(element.attrs["period-us"].as_i64(), Some(1_000_000));
        assert!(element.attrs.get("kind").is_none());
        assert!(element.attrs.get("title").is_none());
        assert!(
            element
                .links
                .iter()
                .any(|link| link.rel == crate::Rel::RelatesTo && link.to == "sensor-task")
        );
        assert_eq!(element.source.line, 11);
    }

    #[test]
    fn table_view_shows_records() {
        let model = Ws::new(&["records.yaml"])
            .file("model/records.yaml", RECORDS)
            .with_element("sensor-task", "software.task", &[])
            .model();
        let out = view(
            &model,
            "\
view: table
kind: records.timer
columns: [id, title, channel, mode, owner, period-us]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| id | title | channel | mode | owner | period-us |
| --- | --- | --- | --- | --- | --- |
| TMR0 | Sensor sampling timer | 0 | periodic | sensor-task | 1000000 |
"
        );
    }

    #[test]
    fn kinds_can_live_in_another_file_and_in_any_order() {
        let loaded = Ws::new(&["records.yaml", "kinds.yaml"])
            .file(
                "model/records.yaml",
                "\
format: puzzle-records/v1
records:
  - kind: timer
    id: TMR0
    channel: \"0\"
    mode: periodic
    owner: sensor-task
    period-us: 1000000
",
            )
            .file(
                "model/kinds.yaml",
                "\
format: puzzle-records/v1
kinds:
  - id: timer
    fields:
      - {id: channel, type: string, required: true}
      - {id: mode, type: enum, values: [oneshot, periodic]}
      - {id: owner, type: ref, ref-kind: software.task}
      - {id: period-us, type: integer}
",
            )
            .with_element("sensor-task", "software.task", &[])
            .load()
            .unwrap();
        let element = loaded.model.element("TMR0").unwrap();
        assert!(
            element
                .links
                .iter()
                .any(|link| link.rel == crate::Rel::RelatesTo && link.to == "sensor-task")
        );
    }

    #[test]
    fn duplicate_kind_id_is_an_id_duplicate_on_the_second() {
        let errors = Ws::new(&["a.yaml", "b.yaml"])
            .file(
                "model/a.yaml",
                "format: puzzle-records/v1\nkinds:\n  - {id: timer}\n",
            )
            .file(
                "model/b.yaml",
                "format: puzzle-records/v1\nkinds:\n  - {id: timer}\n",
            )
            .load()
            .unwrap_err();
        let diagnostic = errors.iter().next().unwrap();
        assert_eq!(diagnostic.code, codes::E_MODEL_ID_DUPLICATE);
        assert_eq!(diagnostic.span.as_ref().unwrap().line, 3);
        assert_eq!(
            diagnostic.hint.as_deref(),
            Some("first defined at model/a.yaml:3")
        );
    }

    #[test]
    fn unknown_kind_and_undefined_field_are_record_errors() {
        let errors = Ws::new(&["records.yaml"])
            .file(
                "model/records.yaml",
                "\
format: puzzle-records/v1
kinds:
  - {id: timer, fields: [{id: channel, type: string}]}
records:
  - {kind: clock, id: C1}
  - {kind: timer, id: T1, channel: a, colour: red}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_RECORD, 5), (codes::E_MODEL_RECORD, 6)]
        );
    }

    #[test]
    fn wrong_type_enum_miss_and_missing_required_are_record_errors() {
        let errors = Ws::new(&["records.yaml"])
            .file(
                "model/records.yaml",
                "\
format: puzzle-records/v1
kinds:
  - id: timer
    fields:
      - {id: channel, type: string, required: true}
      - {id: mode, type: enum, values: [oneshot, periodic]}
      - {id: period-us, type: integer}
records:
  - {kind: timer, id: T1, channel: 0, mode: periodic}
  - {kind: timer, id: T2, channel: a, mode: burst}
  - {kind: timer, id: T3, mode: periodic}
  - {kind: timer, id: T4, channel: a}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_RECORD, 9),
                (codes::E_MODEL_RECORD, 10),
                (codes::E_MODEL_RECORD, 11)
            ]
        );
    }

    #[test]
    fn ref_targets_must_exist_and_have_the_ref_kind() {
        let unknown = Ws::new(&["records.yaml"])
            .file("model/records.yaml", RECORDS)
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&unknown),
            [(codes::E_MODEL_LINK_UNKNOWN, 16)]
        );

        let wrong_kind = Ws::new(&["records.yaml"])
            .file("model/records.yaml", RECORDS)
            .with_element("sensor-task", "software.component", &[])
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&wrong_kind),
            [(codes::E_MODEL_LINK_KIND, 16)]
        );
    }
}
