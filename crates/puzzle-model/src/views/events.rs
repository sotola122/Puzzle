//! The `events` view (spec section 12): events with their codes, sources and
//! indications.

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Out, View, column, scalar_text, table};
use crate::domains::events::KIND;
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[&EventsView];

/// The body of an `events` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only events that apply to this variant.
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
struct EventsView;

const DEFAULT_COLUMNS: [&str; 8] = [
    "code",
    "id",
    "title",
    "severity",
    "source",
    "cause",
    "action",
    "indications",
];

/// Event codes are shown in hex: `0x10` for the integer 16, and a written
/// `"0x…"` string as it is.
fn code_cell(element: &Element) -> Cell {
    let Some(value) = element.attrs.get("code") else {
        return Cell::Empty;
    };
    if let Value::Number(number) = value
        && let Some(code) = number.as_i64()
    {
        return Cell::Text(format!("0x{code:X}"));
    }
    Cell::of(Some(value))
}

fn indications_cell(element: &Element) -> Cell {
    let Some(Value::Array(items)) = element.attrs.get("indications") else {
        return Cell::Empty;
    };
    let indications: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let entry = item.as_object()?;
            let kind = entry.get("kind").and_then(Value::as_str)?;
            Some(match entry.get("value").and_then(scalar_text) {
                Some(value) if !value.is_empty() => format!("{kind}: {value}"),
                _ => kind.to_owned(),
            })
        })
        .collect();
    if indications.is_empty() {
        Cell::Empty
    } else {
        Cell::List(indications)
    }
}

impl View for EventsView {
    fn name(&self) -> &'static str {
        "events"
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
            column("code", "コード", |e: &&Element| code_cell(e)),
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "名前", |e: &&Element| Cell::attr(e, "title")),
            column("severity", "重大度", |e: &&Element| {
                Cell::attr(e, "severity")
            }),
            column("source", "発生元", |e: &&Element| {
                Cell::attr(e, "source")
            }),
            column("cause", "原因", |e: &&Element| Cell::attr(e, "cause")),
            column("action", "対処", |e: &&Element| Cell::attr(e, "action")),
            column("indications", "表示", |e: &&Element| indications_cell(e)),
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
        Ws::new(&["events.yaml"])
            .variants(&["std", "pro"])
            .file(
                "model/events.yaml",
                "\
format: puzzle-events/v1
events:
  - id: sensor-timeout
    code: 0x10
    title: Sensor timeout
    severity: error
    source: sensor.sht40
    cause: No answer.
    action: Retry.
    indications:
      - {kind: log, value: sensor timeout}
      - {kind: led, value: red blink}
    variants: [std]
  - id: broker-unreachable
    code: \"0x0101\"
    title: Broker unreachable
    severity: warning
    source: comm.mqtt
",
            )
            .with_element("sensor.sht40", "software.component", &[])
            .with_element("comm.mqtt", "software.component", &[])
            .model()
    }

    #[test]
    fn default_columns_render_every_field() {
        let out = view(&model(), "view: events\n").unwrap();
        assert_eq!(
            out,
            "\
| コード | ID | 名前 | 重大度 | 発生元 | 原因 | 対処 | 表示 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0x10 | sensor-timeout | Sensor timeout | error | sensor.sht40 | No answer. | Retry. | log: sensor timeout、led: red blink |
| 0x0101 | broker-unreachable | Broker unreachable | warning | comm.mqtt | - | - | - |
"
        );
    }

    #[test]
    fn variant_filter_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: events
variant: pro
columns: [id, code, {field: indications, separator: \" / \"}]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| ID | コード | 表示 |
| --- | --- | --- |
| broker-unreachable | 0x0101 | - |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: events\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: events\ncolumns: [id, colour]\n")),
            codes::E_MODEL_VIEW
        );
    }
}
