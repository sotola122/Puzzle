//! The hazards view (spec section 12): `fmea`, hazards ordered by RPN.

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Out, View, column, table};
use crate::domains::hazards::KIND;
use crate::model::{Element, Model, Rel};

pub(crate) static VIEWS: &[&dyn View] = &[&FmeaView];

/// The body of an `fmea` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only hazards that apply to this variant.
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
struct FmeaView;

fn rpn(element: &Element) -> i64 {
    element
        .attrs
        .get("rpn")
        .and_then(Value::as_i64)
        .unwrap_or_default()
}

impl View for FmeaView {
    fn name(&self) -> &'static str {
        "fmea"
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
        rows.sort_by_key(|element| std::cmp::Reverse(rpn(element)));
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "故障モード", |e: &&Element| {
                Cell::text(e.title.as_deref())
            }),
            column("cause", "原因", |e: &&Element| Cell::attr(e, "cause")),
            column("effect", "影響", |e: &&Element| Cell::attr(e, "effect")),
            column("severity", "S", |e: &&Element| Cell::attr(e, "severity")),
            column("occurrence", "O", |e: &&Element| {
                Cell::attr(e, "occurrence")
            }),
            column("detection", "D", |e: &&Element| Cell::attr(e, "detection")),
            column("rpn", "RPN", |e: &&Element| Cell::attr(e, "rpn")),
            column("mitigations", "対策", |e: &&Element| {
                Cell::List(
                    e.links
                        .iter()
                        .filter(|link| link.rel == Rel::MitigatedBy)
                        .map(|link| link.to.clone())
                        .collect(),
                )
            }),
            column("residual-rpn", "対策後 RPN", |e: &&Element| {
                Cell::attr(e, "residual-rpn")
            }),
            column("status", "状態", |e: &&Element| Cell::attr(e, "status")),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &[
                "id",
                "title",
                "cause",
                "effect",
                "severity",
                "occurrence",
                "detection",
                "rpn",
                "mitigations",
                "residual-rpn",
                "status",
            ],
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
        Ws::new(&["hazards.yaml"])
            .variants(&["std", "pro"])
            .file(
                "model/hazards.yaml",
                "\
format: puzzle-hazards/v1
hazards:
  - id: HZ-STUCK
    title: Stuck high
    cause: Bus lockup.
    effect: Stale value.
    severity: 4
    occurrence: 2
    detection: 3
    mitigations: [REQ-1]
    residual: {severity: 4, occurrence: 1, detection: 2}
    status: mitigated
  - id: HZ-BROWN
    title: Brownout
    cause: Radio surge.
    effect: Restart.
    severity: 8
    occurrence: 2
    detection: 2
    mitigations: [REQ-1, main.U1]
    residual: {severity: 8, occurrence: 1, detection: 2}
    status: open
    variants: [pro]
",
            )
            .with_element("REQ-1", "requirements.requirement", &[])
            .with_element("main.U1", "hardware.component", &[])
            .model()
    }

    #[test]
    fn default_columns_sorted_by_rpn_descending() {
        let out = view(&model(), "view: fmea\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 故障モード | 原因 | 影響 | S | O | D | RPN | 対策 | 対策後 RPN | 状態 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| HZ-BROWN | Brownout | Radio surge. | Restart. | 8 | 2 | 2 | 32 | REQ-1、main.U1 | 16 | open |
| HZ-STUCK | Stuck high | Bus lockup. | Stale value. | 4 | 2 | 3 | 24 | REQ-1 | 8 | mitigated |
"
        );
    }

    #[test]
    fn variant_filter_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: fmea
variant: std
columns: [id, {field: rpn, title: Risk}, mitigations]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| ID | Risk | 対策 |
| --- | --- | --- |
| HZ-STUCK | 24 | REQ-1 |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: fmea\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: fmea\ncolumns: [id, colour]\n")),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: fmea\ngroup: PWR\n")),
            codes::E_MODEL_VIEW
        );
    }
}
