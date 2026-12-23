//! The generic `table` view (spec section 5): the elements of one kind, with
//! columns picked from their fields. Works for every kind, records included.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, Column, ColumnSpec, Out, View, scalar_text};
use crate::model::{Element, Model, Rel};

pub(crate) static VIEWS: &[&dyn View] = &[&TableView];

/// The body of a `table` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The element kind, for example `records.timer`.
    kind: String,
    /// Only elements whose fields equal these values (all of them).
    #[serde(default, rename = "where")]
    filter: BTreeMap<String, Value>,
    /// The field to sort by; load order when omitted.
    #[serde(default)]
    sort: Option<String>,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// `id`, `title`, `variants`, an attribute key, an `x-` key,
    /// `links.<kind>` or `linked-from.<kind>`.
    columns: Vec<ColumnSpec>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct TableView;

/// The value of field `name` of an element, as the `table` view reads it.
pub(crate) fn field(model: &Model, element: &Element, name: &str) -> Option<Value> {
    match name {
        "id" => Some(Value::from(element.id.clone())),
        "title" => element.title.clone().map(Value::from),
        "variants" => element.variants.as_ref().map(|list| {
            Value::Array(
                list.iter()
                    .map(|id| {
                        Value::from(
                            model
                                .variant(id)
                                .map_or_else(|| id.clone(), |v| v.title.clone()),
                        )
                    })
                    .collect(),
            )
        }),
        _ => {
            if let Some(rel) = name.strip_prefix("links.").and_then(Rel::from_name) {
                let targets: Vec<Value> = element
                    .links
                    .iter()
                    .filter(|link| link.rel == rel)
                    .map(|link| Value::from(link.to.clone()))
                    .collect();
                return Some(Value::Array(targets));
            }
            if let Some(rel) = name.strip_prefix("linked-from.").and_then(Rel::from_name) {
                return Some(Value::Array(
                    super::linked_from(model, element, rel)
                        .into_iter()
                        .map(Value::from)
                        .collect(),
                ));
            }
            if name.starts_with("x-") {
                return element.extensions.get(name).cloned();
            }
            element.attrs.get(name).cloned()
        }
    }
}

/// Every field name usable for `elements`.
fn field_names<'a>(elements: impl Iterator<Item = &'a Element>) -> Vec<String> {
    const FIXED: [&str; 3] = ["id", "title", "variants"];
    let mut found: BTreeSet<String> = BTreeSet::new();
    for element in elements {
        if let Value::Object(map) = &element.attrs {
            found.extend(map.keys().cloned());
        }
        found.extend(
            element
                .extensions
                .keys()
                .filter(|k| k.starts_with("x-"))
                .cloned(),
        );
    }
    let mut names: Vec<String> = FIXED.iter().map(|s| (*s).to_owned()).collect();
    names.extend(
        found
            .into_iter()
            .filter(|name| !FIXED.contains(&name.as_str())),
    );
    for rel in Rel::ALL {
        names.push(format!("links.{}", rel.as_str()));
        names.push(format!("linked-from.{}", rel.as_str()));
    }
    names
}

fn matches(actual: Option<&Value>, expected: &Value) -> bool {
    match actual {
        None => expected.is_null(),
        Some(actual) if actual == expected => true,
        Some(actual) => {
            !actual.is_object()
                && !actual.is_array()
                && scalar_text(actual) == scalar_text(expected)
        }
    }
}

fn compare(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    match (a, b) {
        (None | Some(Value::Null), None | Some(Value::Null)) => Ordering::Equal,
        (None | Some(Value::Null), _) => Ordering::Greater,
        (_, None | Some(Value::Null)) => Ordering::Less,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x
            .as_f64()
            .partial_cmp(&y.as_f64())
            .unwrap_or(Ordering::Equal),
        (Some(x), Some(y)) => scalar_text(x).cmp(&scalar_text(y)),
    }
}

impl View for TableView {
    fn name(&self) -> &'static str {
        "table"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<Args>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: Args = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        if model.of_kind(&args.kind).next().is_none() {
            let mut kinds: Vec<&str> = model.elements().iter().map(|e| e.kind.as_str()).collect();
            kinds.sort_unstable();
            kinds.dedup();
            return Err(super::error(
                codes::E_MODEL_VIEW_TARGET,
                format!(
                    "no element of kind `{}`; kinds: {}",
                    args.kind,
                    kinds.join(", ")
                ),
            ));
        }
        let names = field_names(model.of_kind(&args.kind));
        let unknown: Vec<&str> = args
            .filter
            .keys()
            .map(String::as_str)
            .chain(args.sort.as_deref())
            .filter(|name| !names.iter().any(|n| n == name))
            .collect();
        if !unknown.is_empty() {
            return Err(super::error(
                codes::E_MODEL_VIEW,
                format!(
                    "unknown field `{}`; fields: {}",
                    unknown.join("`, `"),
                    names.join(", ")
                ),
            ));
        }
        let mut rows: Vec<&Element> = model
            .of_kind(&args.kind)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .filter(|element| {
                args.filter
                    .iter()
                    .all(|(name, expected)| matches(field(model, element, name).as_ref(), expected))
            })
            .collect();
        if let Some(key) = &args.sort {
            rows.sort_by(|a, b| {
                compare(field(model, a, key).as_ref(), field(model, b, key).as_ref())
            });
        }
        let columns: Vec<Column<'_, &Element>> = names
            .iter()
            .map(|name| Column {
                name: Cow::Borrowed(name.as_str()),
                title: Cow::Borrowed(name.as_str()),
                cell: Box::new(move |element: &&Element| {
                    Cell::of(field(model, element, name).as_ref())
                }),
            })
            .collect();
        super::table(
            out,
            &columns,
            Some(args.columns.as_slice()),
            &[],
            &rows,
            &args.table,
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, first_code, view};
    use puzzle_diag::codes;

    fn model() -> crate::Model {
        Ws::new(&["requirements.yaml"])
            .variants(&["std", "pro"])
            .file(
                "model/requirements.yaml",
                "\
format: puzzle-requirements/v1
requirements:
  - {id: REQ-SNS-002, text: Reads humidity., priority: should, x-owner: sensing}
  - {id: REQ-SNS-001, text: Reads temperature., priority: must, variants: [pro]}
  - {id: REQ-SNS-003, text: Reads pressure., priority: must, links: {refines: [REQ-SNS-001]}}
",
            )
            .model()
    }

    #[test]
    fn where_sort_links_and_extensions() {
        let out = view(
            &model(),
            "\
view: table
kind: requirements.requirement
where: {priority: must}
sort: id
columns: [id, title, variants, links.refines, linked-from.refines, {field: x-owner, title: Owner}]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| id | title | variants | links.refines | linked-from.refines | Owner |
| --- | --- | --- | --- | --- | --- |
| REQ-SNS-001 | Reads temperature. | PRO | - | REQ-SNS-003 | - |
| REQ-SNS-003 | Reads pressure. | - | REQ-SNS-001 | - | - |
"
        );
    }

    #[test]
    fn extension_column_and_variant_filter() {
        let out = view(
            &model(),
            "view: table\nkind: requirements.requirement\nvariant: std\ncolumns: [id, x-owner]\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "| id | x-owner |\n| --- | --- |\n| REQ-SNS-002 | sensing |\n| REQ-SNS-003 | - |\n"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(
                &model,
                "view: table\nkind: records.timer\ncolumns: [id]\n"
            )),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: table\nkind: requirements.requirement\ncolumns: [colour]\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: table\nkind: requirements.requirement\nwhere: {priority: may}\ncolumns: [id]\n"
            )),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: table\nkind: requirements.requirement\n"
            )),
            codes::E_MODEL_VIEW
        );
    }
}
