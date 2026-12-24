//! The `parameters` view (spec section 12): firmware parameters with their
//! range, enum values and storage.

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Out, View, column, scalar_text, table};
use crate::domains::parameters::KIND;
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[&ParametersView];

/// The body of a `parameters` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only parameters that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; every column when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct ParametersView;

const DEFAULT_COLUMNS: [&str; 11] = [
    "id",
    "title",
    "type",
    "unit",
    "default",
    "range",
    "values",
    "storage",
    "access",
    "applies",
    "description",
];

fn range_cell(element: &Element) -> Cell {
    let min = element.attrs.get("min").and_then(scalar_text);
    let max = element.attrs.get("max").and_then(scalar_text);
    match (min, max) {
        (Some(min), Some(max)) => Cell::Text(format!("{min}〜{max}")),
        (Some(min), None) => Cell::Text(format!("{min}〜")),
        (None, Some(max)) => Cell::Text(format!("〜{max}")),
        (None, None) => Cell::Empty,
    }
}

fn values_cell(element: &Element) -> Cell {
    let Some(Value::Array(items)) = element.attrs.get("values") else {
        return Cell::Empty;
    };
    let values: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let entry = item.as_object()?;
            let value = entry.get("value").and_then(scalar_text)?;
            Some(match entry.get("meaning").and_then(Value::as_str) {
                Some(meaning) => format!("{value}: {meaning}"),
                None => value,
            })
        })
        .collect();
    if values.is_empty() {
        Cell::Empty
    } else {
        Cell::List(values)
    }
}

fn storage_cell(element: &Element) -> Cell {
    let Some(storage) = element.attrs.get("storage").and_then(Value::as_object) else {
        return Cell::Empty;
    };
    let Some(kind) = storage.get("kind").and_then(Value::as_str) else {
        return Cell::Empty;
    };
    let namespace = storage
        .get("namespace")
        .and_then(Value::as_str)
        .unwrap_or("");
    let key = storage.get("key").and_then(Value::as_str).unwrap_or("");
    Cell::Text(format!("{kind}:{namespace}/{key}"))
}

impl View for ParametersView {
    fn name(&self) -> &'static str {
        "parameters"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<Args>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: Args = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let rows: Vec<&Element> = model
            .of_kind(KIND)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "名前", |e: &&Element| Cell::attr(e, "title")),
            column("type", "型", |e: &&Element| Cell::attr(e, "type")),
            column("unit", "単位", |e: &&Element| Cell::attr(e, "unit")),
            column("default", "既定値", |e: &&Element| {
                Cell::attr(e, "default")
            }),
            column("range", "範囲", |e: &&Element| range_cell(e)),
            column("values", "値の意味", |e: &&Element| values_cell(e)),
            column("storage", "保存先", |e: &&Element| storage_cell(e)),
            column("access", "アクセス", |e: &&Element| {
                Cell::attr(e, "access")
            }),
            column("applies", "反映", |e: &&Element| Cell::attr(e, "applies")),
            column("description", "説明", |e: &&Element| {
                Cell::attr(e, "description")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &DEFAULT_COLUMNS,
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
        Ws::new(&["parameters.yaml"])
            .variants(&["std", "pro"])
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
    description: Seconds between publications.
  - id: mqtt-qos
    title: MQTT QoS
    type: enum
    default: 1
    values:
      - {value: 0, meaning: At most once}
      - {value: 1, meaning: At least once}
    storage: {kind: nvs, namespace: gw, key: mqtt_qos}
    access: rw
    applies: reboot
    variants: [pro]
",
            )
            .model()
    }

    #[test]
    fn default_columns_render_every_field() {
        let out = view(&model(), "view: parameters\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 名前 | 型 | 単位 | 既定値 | 範囲 | 値の意味 | 保存先 | アクセス | 反映 | 説明 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| report-interval | Report interval | uint | s | 60 | 10〜3600 | - | nvs:gw/report_s | rw | immediate | Seconds between publications. |
| mqtt-qos | MQTT QoS | enum | - | 1 | - | 0: At most once、1: At least once | nvs:gw/mqtt_qos | rw | reboot | - |
"
        );
    }

    #[test]
    fn variant_filter_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: parameters
variant: std
columns: [id, {field: storage, title: Store}]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| ID | Store |
| --- | --- |
| report-interval | nvs:gw/report_s |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: parameters\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: parameters\ncolumns: [id, colour]\n")),
            codes::E_MODEL_VIEW
        );
    }
}
