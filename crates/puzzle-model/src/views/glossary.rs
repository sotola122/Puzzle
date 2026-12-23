//! The `glossary` view (spec section 12): terms ordered by reading, then
//! term.

use std::cmp::Ordering;

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Out, View, column, table};
use crate::domains::glossary::KIND;
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[&GlossaryView];

/// The body of a `glossary` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only terms that apply to this variant.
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
struct GlossaryView;

const DEFAULT_COLUMNS: [&str; 4] = ["term", "reading", "aliases", "definition"];

fn reading(element: &Element) -> Option<&str> {
    element
        .attrs
        .get("reading")
        .and_then(Value::as_str)
        .filter(|reading| !reading.trim().is_empty())
}

fn term(element: &Element) -> &str {
    element
        .attrs
        .get("term")
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn compare(a: &Element, b: &Element) -> Ordering {
    match (reading(a), reading(b)) {
        (Some(left), Some(right)) => left
            .cmp(right)
            .then_with(|| term(a).cmp(term(b)))
            .then_with(|| a.id.cmp(&b.id)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => term(a).cmp(term(b)).then_with(|| a.id.cmp(&b.id)),
    }
}

impl View for GlossaryView {
    fn name(&self) -> &'static str {
        "glossary"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<Args>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: Args = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let mut rows: Vec<&Element> = model
            .of_kind(KIND)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        rows.sort_by(|a, b| compare(a, b));
        let columns = [
            column("term", "用語", |e: &&Element| Cell::attr(e, "term")),
            column("reading", "読み", |e: &&Element| Cell::attr(e, "reading")),
            column("aliases", "別名", |e: &&Element| Cell::attr(e, "aliases")),
            column("definition", "定義", |e: &&Element| {
                Cell::attr(e, "definition")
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
        Ws::new(&["glossary.yaml"])
            .variants(&["std", "pro"])
            .file(
                "model/glossary.yaml",
                "\
format: puzzle-glossary/v1
terms:
  - id: frame
    term: フレーム
    reading: ふれーむ
    definition: One transmission.
  - id: gateway
    term: ゲートウェイ
    aliases: [GW]
    definition: Connects sensors.
  - id: idle
    term: 待機電流
    reading: たいきでんりゅう
    definition: Current while idle.
    variants: [pro]
  - id: reading
    term: 計測値
    reading: けいそくち
    aliases: [測定値, サンプル]
    definition: A measured value.
",
            )
            .model()
    }

    #[test]
    fn default_order_is_by_reading_then_term() {
        let out = view(&model(), "view: glossary\n").unwrap();
        assert_eq!(
            out,
            "\
| 用語 | 読み | 別名 | 定義 |
| --- | --- | --- | --- |
| 計測値 | けいそくち | 測定値、サンプル | A measured value. |
| 待機電流 | たいきでんりゅう | - | Current while idle. |
| フレーム | ふれーむ | - | One transmission. |
| ゲートウェイ | - | GW | Connects sensors. |
"
        );
    }

    #[test]
    fn variant_filter_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: glossary
variant: std
columns: [term, {field: aliases, title: Also, separator: \" / \"}]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| 用語 | Also |
| --- | --- |
| 計測値 | 測定値 / サンプル |
| フレーム | - |
| ゲートウェイ | GW |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: glossary\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: glossary\ncolumns: [term, colour]\n")),
            codes::E_MODEL_VIEW
        );
    }
}
