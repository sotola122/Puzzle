//! The `requirements` view (spec section 6): requirements filtered by group,
//! status and variant. The reference implementation of a table view.

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, OneOrMany, Out, View, column, table};
use crate::domains::requirements::{KIND, Status};
use crate::model::{Element, Model, Rel};

pub(crate) static VIEWS: &[&dyn View] = &[&RequirementsView];

/// The body of a `requirements` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only requirements of this group (or these groups).
    #[serde(default)]
    group: Option<OneOrMany<String>>,
    /// Only requirements with this status (or these statuses).
    #[serde(default)]
    status: Option<OneOrMany<Status>>,
    /// Only requirements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[id, text, variants]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct RequirementsView;

impl View for RequirementsView {
    fn name(&self) -> &'static str {
        "requirements"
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
            .filter(|element| {
                args.group.as_ref().is_none_or(|groups| {
                    element
                        .attrs
                        .get("group")
                        .and_then(Value::as_str)
                        .is_some_and(|group| groups.contains(&group.to_owned()))
                })
            })
            .filter(|element| {
                args.status.as_ref().is_none_or(|statuses| {
                    element
                        .attrs
                        .get("status")
                        .and_then(|value| Status::deserialize(value).ok())
                        .is_some_and(|status| statuses.contains(&status))
                })
            })
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("text", "要件", |e: &&Element| Cell::attr(e, "text")),
            column("variants", "対象", |e: &&Element| {
                Cell::List(super::variant_titles(model, e))
            }),
            column("status", "状態", |e: &&Element| Cell::attr(e, "status")),
            column("priority", "優先度", |e: &&Element| {
                Cell::attr(e, "priority")
            }),
            column("rationale", "根拠", |e: &&Element| {
                Cell::attr(e, "rationale")
            }),
            column("resolution", "解消条件", |e: &&Element| {
                Cell::attr(e, "resolution")
            }),
            column("disposition", "扱い", |e: &&Element| {
                Cell::attr(e, "disposition")
            }),
            column("verified-by", "検証", |e: &&Element| {
                Cell::List(super::linked_from(model, e, Rel::Verifies))
            }),
            column("satisfied-by", "実現", |e: &&Element| {
                Cell::List(super::linked_from(model, e, Rel::Satisfies))
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "text", "variants"],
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
groups:
  - {id: PWR, title: Power}
  - {id: NET, title: Network}
requirements:
  - {id: REQ-PWR-001, group: PWR, text: Starts within 2 s.}
  - {id: REQ-PWR-002, group: PWR, text: \"Survives a 12 V | 24 V swap.\", variants: [pro], priority: must}
  - {id: REQ-NET-001, group: NET, text: Reconnects., status: draft}
  - {id: OUT-NET-001, group: NET, text: No mesh., status: out-of-scope, disposition: Later release.}
",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .model()
    }

    #[test]
    fn default_columns_and_variant_titles() {
        let out = view(&model(), "view: requirements\ngroup: PWR\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 要件 | 対象 |
| --- | --- | --- |
| REQ-PWR-001 | Starts within 2 s. | STD、PRO |
| REQ-PWR-002 | Survives a 12 V \\| 24 V swap. | PRO |
"
        );
    }

    #[test]
    fn status_list_variant_filter_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: requirements
status: [draft, out-of-scope]
variant: std
columns: [id, {field: disposition, title: Handling}, verified-by]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| ID | Handling | 検証 |
| --- | --- | --- |
| REQ-NET-001 | - | - |
| OUT-NET-001 | Later release. | - |
"
        );
    }

    #[test]
    fn verified_by_lists_the_tests() {
        let out = view(
            &model(),
            "view: requirements\ngroup: PWR\nvariant: std\ncolumns: [id, verified-by]\n",
        )
        .unwrap();
        assert!(out.contains("| REQ-PWR-001 | sys/PWR-001 |"));
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: requirements\ngroup: SNS\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(&model, "view: requirements\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: requirements\ncolumns: [id, colour]\n")),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: requirements\nstatus: done\n")),
            codes::E_MODEL_VIEW
        );
    }
}
