//! The generic `trace` view (spec section 5): a matrix of the elements of one
//! kind (rows) against another (columns), with `●` where a link of the given
//! kind joins them, in either direction.

use std::collections::HashSet;

use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Out, View};
use crate::model::{Element, Model, Rel};

pub(crate) static VIEWS: &[&dyn View] = &[&TraceView];

/// The body of a `trace` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Args {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The kind of the row elements, for example `test.item`.
    rows: String,
    /// The kind of the column elements, for example `requirements.requirement`.
    columns: String,
    /// The link kind that marks a cell.
    rel: Rel,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct TraceView;

/// The cell mark of a linked pair.
const MARK: &str = "●";

impl View for TraceView {
    fn name(&self) -> &'static str {
        "trace"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<Args>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: Args = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let rows = select(model, &args.rows, args.variant.as_deref())?;
        let columns = select(model, &args.columns, args.variant.as_deref())?;
        super::nonempty(&rows)?;
        super::nonempty(&columns)?;
        let mut linked: HashSet<(&str, &str)> = HashSet::new();
        for element in model.elements() {
            for link in element.links.iter().filter(|link| link.rel == args.rel) {
                linked.insert((element.id.as_str(), link.to.as_str()));
                linked.insert((link.to.as_str(), element.id.as_str()));
            }
        }
        let mut headers = Vec::with_capacity(columns.len() + 1);
        headers.push("ID".to_owned());
        headers.extend(columns.iter().map(|column| column.id.clone()));
        let body: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                let mut cells = Vec::with_capacity(columns.len() + 1);
                cells.push(super::escape(&row.id));
                cells.extend(columns.iter().map(|column| {
                    if linked.contains(&(row.id.as_str(), column.id.as_str())) {
                        MARK.to_owned()
                    } else {
                        "-".to_owned()
                    }
                }));
                cells
            })
            .collect();
        let ids: Vec<Option<&str>> = rows.iter().map(|row| Some(row.id.as_str())).collect();
        super::write_table(out, &headers, &body, &ids, &args.table);
        Ok(())
    }
}

/// The elements of `kind` that apply to `variant`; `E_MODEL_VIEW_TARGET` when
/// the model has no element of that kind at all.
fn select<'m>(
    model: &'m Model,
    kind: &str,
    variant: Option<&str>,
) -> Result<Vec<&'m Element>, Diagnostics> {
    if model.of_kind(kind).next().is_none() {
        return Err(super::error(
            codes::E_MODEL_VIEW_TARGET,
            format!("no element of kind `{kind}`"),
        ));
    }
    Ok(model
        .of_kind(kind)
        .filter(|element| super::in_variant(element, variant))
        .collect())
}

#[cfg(test)]
mod tests {
    use crate::Rel;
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
  - {id: REQ-PWR-001, text: A}
  - {id: REQ-PWR-002, text: B, variants: [pro]}
",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .with_test_element("sys/PWR-002", &["REQ-PWR-001", "REQ-PWR-002"])
            .with_element("sys/PWR-003", "test.item", &[(Rel::Refines, "REQ-PWR-002")])
            .model()
    }

    #[test]
    fn marks_links_of_the_kind_in_either_direction() {
        let out = view(
            &model(),
            "view: trace\nrows: requirements.requirement\ncolumns: test.item\nrel: verifies\ntable: [compact, landscape]\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact, landscape -->
| ID | sys/PWR-001 | sys/PWR-002 | sys/PWR-003 |
| --- | --- | --- | --- |
| REQ-PWR-001 | ● | ● | - |
| REQ-PWR-002 | - | ● | - |
"
        );
    }

    #[test]
    fn variant_filter_drops_rows() {
        let out = view(
            &model(),
            "view: trace\nrows: test.item\ncolumns: requirements.requirement\nrel: verifies\nvariant: std\n",
        )
        .unwrap();
        assert!(out.contains("| ID | REQ-PWR-001 |\n"));
        assert!(!out.contains("REQ-PWR-002"));
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(
                &model,
                "view: trace\nrows: hardware.net\ncolumns: test.item\nrel: verifies\n"
            )),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: trace\nrows: test.item\ncolumns: test.item\nrel: blocks\n"
            )),
            codes::E_MODEL_VIEW
        );
    }
}
