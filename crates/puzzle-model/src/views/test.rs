//! The test views (spec section 7): `test-items`, `test-cases` and
//! `test-coverage`.

use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, OneOrMany, Out, View, column, table};
use crate::domains::test::{CASE, ITEM, SUITE};
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[&TestItems, &TestCases, &TestCoverage];

/// The body of a `test-items` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ItemsArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only items of this suite (or these suites).
    #[serde(default)]
    suite: Option<OneOrMany<String>>,
    /// Only items of this area (or these areas).
    #[serde(default)]
    area: Option<OneOrMany<String>>,
    /// Only items of this category (or these categories).
    #[serde(default)]
    category: Option<OneOrMany<String>>,
    /// Only items that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[id, title, summary, expected]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// The body of a `test-cases` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct CasesArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only cases that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; all seven when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// The body of a `test-coverage` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct CoverageArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The suite whose `scope` is shown.
    suite: String,
    /// The columns; all six when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// `attrs[key]` is one of `wanted` (no filter when `None`).
fn matches(element: &Element, key: &str, wanted: Option<&OneOrMany<String>>) -> bool {
    wanted.is_none_or(|wanted| {
        element
            .attrs
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|value| wanted.contains(&value.to_owned()))
    })
}

/// `E_MODEL_VIEW_TARGET` when the model has no element of `kind` at all.
fn any_of(model: &Model, kind: &str, what: &str) -> Result<(), Diagnostics> {
    if model.of_kind(kind).next().is_none() {
        return Err(super::error(
            codes::E_MODEL_VIEW_TARGET,
            format!("the model has no {what}"),
        ));
    }
    Ok(())
}

/// The item id within its suite (`PWR-001` of `sys/PWR-001`).
fn local_id(element: &Element) -> &str {
    element
        .attrs
        .get("suite")
        .and_then(Value::as_str)
        .and_then(|suite| element.id.strip_prefix(suite))
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(&element.id)
}

/// The steps numbered from 1, one per line.
fn numbered_steps(element: &Element) -> Cell {
    let steps: Vec<String> = element
        .attrs
        .get("steps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
        .map(|(index, step)| format!("{}. {}", index + 1, super::escape(step)))
        .collect();
    Cell::Raw(steps.join("<br>"))
}

#[derive(Debug, Clone, Copy)]
struct TestItems;

impl View for TestItems {
    fn name(&self) -> &'static str {
        "test-items"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<ItemsArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: ItemsArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        any_of(model, ITEM, "test items")?;
        match &args.suite {
            Some(OneOrMany::One(suite)) => {
                super::target(model, suite, SUITE)?;
            }
            Some(OneOrMany::Many(suites)) => {
                for suite in suites {
                    super::target(model, suite, SUITE)?;
                }
            }
            None => {}
        }
        let rows: Vec<&Element> = model
            .of_kind(ITEM)
            .filter(|element| element.attrs.get("retired").is_none())
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .filter(|element| matches(element, "suite", args.suite.as_ref()))
            .filter(|element| matches(element, "area", args.area.as_ref()))
            .filter(|element| matches(element, "category", args.category.as_ref()))
            .collect();
        let columns = [
            column("id", "番号", |e: &&Element| {
                Cell::Text(local_id(e).to_owned())
            }),
            column("group", "中項目", |e: &&Element| Cell::attr(e, "group")),
            column("title", "小項目", |e: &&Element| Cell::attr(e, "title")),
            column("class", "区分", |e: &&Element| Cell::attr(e, "class")),
            column("summary", "概要", |e: &&Element| Cell::attr(e, "summary")),
            column("steps", "手順", |e: &&Element| numbered_steps(e)),
            column("expected", "期待結果", |e: &&Element| {
                Cell::attr(e, "expected")
            }),
            column("requirements", "要件", |e: &&Element| {
                Cell::attr(e, "requirements")
            }),
            column("basis", "根拠", |e: &&Element| Cell::attr(e, "basis")),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "title", "summary", "expected"],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct TestCases;

impl View for TestCases {
    fn name(&self) -> &'static str {
        "test-cases"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<CasesArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: CasesArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        any_of(model, CASE, "test cases")?;
        let rows: Vec<&Element> = model
            .of_kind(CASE)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("level", "レベル", |e: &&Element| Cell::attr(e, "level")),
            column("category", "分類", |e: &&Element| {
                Cell::attr(e, "category")
            }),
            column("input", "手順/入力", |e: &&Element| {
                Cell::attr(e, "input")
            }),
            column("expected", "期待結果", |e: &&Element| {
                Cell::attr(e, "expected")
            }),
            column("requirements", "関連要件", |e: &&Element| {
                Cell::attr(e, "requirements")
            }),
            column("priority", "優先度", |e: &&Element| {
                Cell::attr(e, "priority")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &[
                "id",
                "level",
                "category",
                "input",
                "expected",
                "requirements",
                "priority",
            ],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct TestCoverage;

impl View for TestCoverage {
    fn name(&self) -> &'static str {
        "test-coverage"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<CoverageArgs>(self.name())
    }

    /// One row per scope heading: the suite's computed `coverage-rows`.
    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: CoverageArgs = super::args(args)?;
        let suite = super::target(model, &args.suite, SUITE)?;
        out.about(suite);
        let rows: &[Value] = suite
            .attrs
            .get("coverage-rows")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        let columns = [
            column("doc", "文書", |r: &Value| Cell::of(r.get("doc"))),
            column("number", "番号", |r: &Value| Cell::of(r.get("number"))),
            column("heading", "見出し", |r: &Value| Cell::of(r.get("text"))),
            column("status", "状態", |r: &Value| Cell::of(r.get("status"))),
            column("items", "項目", |r: &Value| Cell::of(r.get("items"))),
            column("reason", "理由", |r: &Value| Cell::of(r.get("reason"))),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["doc", "number", "heading", "status", "items", "reason"],
            rows,
            &args.table,
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::domains::test::tests::clean;
    use crate::testing::{first_code, view};
    use puzzle_diag::codes;

    #[test]
    fn test_items_default_columns_leave_retired_items_out() {
        let model = clean().model();
        let out = view(&model, "view: test-items\nsuite: sys\narea: PWR\n").unwrap();
        assert_eq!(
            out,
            "\
| 番号 | 小項目 | 概要 | 期待結果 |
| --- | --- | --- | --- |
| PWR-001 | Boot current | The current stays low. | Below 40 mA. |
| PWR-002-30-lo | Rail at 30 V, lo load | Runs at 30 V. | No reset. |
| PWR-002-36-lo | Rail at 36 V, lo load | Runs at 36 V. | No reset. |
"
        );
    }

    #[test]
    fn test_items_steps_are_numbered_lines() {
        let model = clean().model();
        let out = view(
            &model,
            "view: test-items\ncategory: FUNC\ncolumns: [id, group, class, steps, requirements, basis]\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| 番号 | 中項目 | 区分 | 手順 | 要件 | 根拠 |
| --- | --- | --- | --- | --- | --- |
| PWR-001 | Boot | normal | 1. Power on.<br>2. Measure the current. | REQ-PWR-001 | spec#Power > Boot current |
| PWR-002-30-lo | Rails | normal | 1. Set 30 V with lo load. | REQ-PWR-001 | spec#Rail tolerance |
| PWR-002-36-lo | Rails | normal | 1. Set 36 V with lo load. | REQ-PWR-001 | spec#Rail tolerance |
"
        );
    }

    #[test]
    fn test_cases_default_columns() {
        let model = clean().model();
        let out = view(&model, "view: test-cases\ntable: [compact]\n").unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| ID | レベル | 分類 | 手順/入力 | 期待結果 | 関連要件 | 優先度 |
| --- | --- | --- | --- | --- | --- | --- |
| TC-PWR-001 | System | Power | Boot on the bench. | Below 40 mA. | REQ-PWR-001 | High |
"
        );
    }

    #[test]
    fn test_coverage_lists_the_scope_headings() {
        let model = clean().model();
        let out = view(&model, "view: test-coverage\nsuite: sys\n").unwrap();
        assert_eq!(
            out,
            "\
| 文書 | 番号 | 見出し | 状態 | 項目 | 理由 |
| --- | --- | --- | --- | --- | --- |
| spec | 3. | Power | item | PWR-001、PWR-002-30-lo、PWR-002-36-lo | - |
| spec | 3.1. | Boot current | item | PWR-001 | - |
| spec | 3.2. | Rail tolerance | item | PWR-002-30-lo、PWR-002-36-lo | - |
"
        );
    }

    #[test]
    fn errors() {
        let model = clean().model();
        assert_eq!(
            first_code(view(&model, "view: test-coverage\nsuite: lab\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: test-items\nsuite: lab\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: test-items\narea: NET\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(&model, "view: test-coverage\n")),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: test-cases\ncolumns: [id, owner]\n")),
            codes::E_MODEL_VIEW
        );
    }
}
