//! `puzzle-test/v1` (spec section 7): test suites, items, test-design cases,
//! environments, procedures and quality characteristics.
//!
//! `load` makes the elements of one file. `check` reads every test file again
//! from the loaded sources (`CheckCx::sources`) and runs the suite rules of
//! [`validate`] over all of them, then sets the computed attributes.
//!
//! Elements (attrs are the YAML keys as written, minus `id`, `variants` and
//! `links`, unless noted):
//! - `test.suite` `<suite>`, from the defining file (the one with `title`):
//!   `title` and the suite-definition keys. Computed: `coverage-rows`, and
//!   `quality` (`marks`, `axes` of every file of the suite) when any file has
//!   one.
//! - `test.item` `<suite>/<id>`: the keys after `defaults`, plus `suite`. A
//!   matrix item is one element per row, `<suite>/<id>-<v1>-<v2>`, with the
//!   placeholders substituted, no `matrix` and `matrix-of: <id>`. An item
//!   without `id` has no element. Links (added by [`add_item_links`] from
//!   the item's attrs after the graph checks): `requirements` → `verifies`
//!   (not for a retired item, which verifies nothing), `case` → `refines`.
//!   Computed: `basis-resolved`.
//! - `test.case` `<id>` (model-wide): `requirements` → `verifies`.
//! - `test.environment`, `test.procedure` `<suite>/<id>`, plus `suite`.
//!   Computed: `reference-resolved` when `reference` resolved.
//! - `test.characteristic` `<suite>/<id>`, plus `suite`.
//!
//! The test rules report a second suite definition, a repeated item or row id
//! and a repeated characteristic themselves, so such a duplicate adds no
//! element and the model graph does not report it again.

mod basis;
mod coverage;
mod ids;
mod matrix;
mod quality;
mod types;
mod validate;

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes, slash_path};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{CheckCx, Domain, Draft, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Link, Model, Rel};
use crate::source::{self, SourceFile};
use types::{DEFINITION_KEYS, Finding, TestFile};
use validate::{HeadingAt, Validation};

pub(crate) const FORMAT: &str = "puzzle-test/v1";
pub(crate) const SUITE: &str = "test.suite";
pub(crate) const ITEM: &str = "test.item";
pub(crate) const CASE: &str = "test.case";
pub(crate) const ENVIRONMENT: &str = "test.environment";
pub(crate) const PROCEDURE: &str = "test.procedure";
pub(crate) const CHARACTERISTIC: &str = "test.characteristic";

/// The keys a suite-scoped element's attrs leave out.
const OWN_KEYS: &[&str] = &["id", "variants", "links"];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Test;

impl Domain for Test {
    fn name(&self) -> &'static str {
        "test"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<TestFile>(
            FORMAT,
            "Puzzle test suites, items and cases (puzzle-test/v1)",
        )
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let mut doc: TestFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        doc.restore_order(&file.positions);
        let mut taken = Taken::of(cx);
        let suite = doc.suite.take();
        if let (Some(suite), Some(title)) = (&suite, &doc.title)
            && taken.claim(SUITE, suite)
        {
            let mut attrs = Map::new();
            for key in std::iter::once("title").chain(DEFINITION_KEYS.iter().copied()) {
                if let Some(value) = file.value.get(key) {
                    attrs.insert(key.to_owned(), value.clone());
                }
            }
            cx.add(
                file,
                Draft::new("", suite, SUITE)
                    .title(Some(title.clone()))
                    .attrs(Value::Object(attrs)),
            );
        }
        // Blocks in written order, so elements follow the file.
        for key in file.keys_in_order("") {
            match (key.as_str(), &suite) {
                ("items", Some(suite)) => add_items(file, &mut doc, suite, &mut taken, cx),
                ("environments", Some(suite)) => {
                    for (index, environment) in doc.environments.iter().flatten().enumerate() {
                        let pointer = format!("/environments/{index}");
                        let id = format!("{suite}/{}", environment.id);
                        let draft = Draft::new(pointer, id, ENVIRONMENT)
                            .title(Some(environment.title.clone()))
                            .variants(environment.variants.clone())
                            .links(environment.links.as_ref());
                        add_scoped(file, draft, suite, cx);
                    }
                }
                ("procedures", Some(suite)) => {
                    for (index, procedure) in doc.procedures.iter().flatten().enumerate() {
                        let pointer = format!("/procedures/{index}");
                        let id = format!("{suite}/{}", procedure.id);
                        let draft = Draft::new(pointer, id, PROCEDURE)
                            .title(Some(procedure.title.clone()))
                            .variants(procedure.variants.clone())
                            .links(procedure.links.as_ref());
                        add_scoped(file, draft, suite, cx);
                    }
                }
                ("quality", Some(suite)) => {
                    let characteristics = doc.quality.iter().flat_map(|q| &q.characteristics);
                    for (index, characteristic) in characteristics.enumerate() {
                        let id = format!("{suite}/{}", characteristic.id);
                        if taken.claim(CHARACTERISTIC, &id) {
                            let pointer = format!("/quality/characteristics/{index}");
                            let draft = Draft::new(pointer, id, CHARACTERISTIC)
                                .variants(characteristic.variants.clone())
                                .links(characteristic.links.as_ref());
                            add_scoped(file, draft, suite, cx);
                        }
                    }
                }
                ("cases", _) => add_cases(file, &doc, cx),
                _ => {}
            }
        }
    }

    fn check(&self, model: &Model, docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        // A file that failed to read, parse, be recognized or pass its schema
        // is not among the loaded sources. Any such file stops every rule
        // below (the reference behavior's first stop point); its own
        // diagnostics are already reported.
        if cx.sources().len() + 1 < model.sources.len() {
            return;
        }
        let mut files: Vec<(PathBuf, TestFile)> = Vec::new();
        for source in cx.sources() {
            if !format_is(&source.value, FORMAT) {
                continue;
            }
            let (Ok(mut doc), Some(file)) = (
                TestFile::deserialize(&source.value),
                model.file_index(&source.rel),
            ) else {
                return;
            };
            doc.restore_order(&model.sources[file].positions);
            files.push((source.rel.clone(), doc));
        }
        if files.is_empty() {
            return;
        }
        let documents = Documents {
            docs,
            failed: RefCell::new(Vec::new()),
        };
        let validation = validate::validate(&files, &documents);
        let kind_of = |id: &str| model.element(id).map(|element| element.kind.as_str());
        let links = validate::check_links(&files, &kind_of);
        for finding in validation.findings.iter().chain(&links) {
            let diagnostic = place(cx, &files, finding);
            cx.push(diagnostic);
        }
        for failed in documents.failed.into_inner() {
            for diagnostic in failed {
                cx.push(diagnostic);
            }
        }
        for finding in &validation.coverage_errors {
            let diagnostic = place(cx, &files, finding);
            cx.defer(diagnostic);
        }
        computed(&files, &validation, docs, cx);
    }
}

/// Adds the `verifies` and `refines` links of every `test.item` element after
/// the graph checks, so the domain checks see them without validating the
/// links again: [`validate::check_links`] validates the source items once
/// each, including items without an element.
pub(crate) fn add_item_links(model: &mut Model) {
    for element in &mut model.elements {
        if element.kind != ITEM {
            continue;
        }
        let mut additions = Vec::new();
        if element.attrs.get("retired").is_none()
            && let Some(requirements) = element.attrs.get("requirements").and_then(Value::as_array)
        {
            for requirement in requirements.iter().filter_map(Value::as_str) {
                additions.push(Link {
                    rel: Rel::Verifies,
                    to: requirement.to_owned(),
                });
            }
        }
        if let Some(case) = element.attrs.get("case").and_then(Value::as_str) {
            additions.push(Link {
                rel: Rel::Refines,
                to: case.to_owned(),
            });
        }
        additions.append(&mut element.links);
        element.links = additions;
    }
    model.reindex();
}

/// Ids a duplicate would collide with where the test rules report the
/// duplicate themselves (see the module docs).
struct Taken(HashSet<(&'static str, String)>);

impl Taken {
    fn of(cx: &LoadCx) -> Taken {
        Taken(
            cx.elements
                .iter()
                .filter_map(|element| {
                    [SUITE, ITEM, CHARACTERISTIC]
                        .into_iter()
                        .find(|kind| *kind == element.kind)
                        .map(|kind| (kind, element.id.clone()))
                })
                .collect(),
        )
    }

    /// False when `id` of `kind` exists already.
    fn claim(&mut self, kind: &'static str, id: &str) -> bool {
        self.0.insert((kind, id.to_owned()))
    }
}

/// Adds an environment, procedure or characteristic: its keys as attrs,
/// plus `suite`.
fn add_scoped(file: &SourceFile, draft: Draft, suite: &str, cx: &mut LoadCx) {
    let mut attrs = file.attrs(&draft.pointer, OWN_KEYS);
    attrs["suite"] = Value::from(suite);
    cx.add(file, draft.attrs(attrs));
}

fn add_cases(file: &SourceFile, doc: &TestFile, cx: &mut LoadCx) {
    for (index, case) in doc.cases.iter().flatten().enumerate() {
        let pointer = format!("/cases/{index}");
        let mut draft = Draft::new(&pointer, &case.id, CASE)
            .attrs(file.attrs(&pointer, OWN_KEYS))
            .variants(case.variants.clone());
        for (position, target) in case.requirements.iter().flatten().enumerate() {
            draft = draft.link(
                Rel::Verifies,
                target,
                format!("{pointer}/requirements/{position}"),
            );
        }
        cx.add(file, draft.links(case.links.as_ref()));
    }
}

/// One element per row of every item of `doc` (module docs).
fn add_items(
    file: &SourceFile,
    doc: &mut TestFile,
    suite: &str,
    taken: &mut Taken,
    cx: &mut LoadCx,
) {
    let defaults = doc.defaults.take().unwrap_or_default();
    for (index, mut item) in doc.items.take().into_iter().flatten().enumerate() {
        let pointer = format!("/items/{index}");
        for (own, default) in [
            (&mut item.area, &defaults.area),
            (&mut item.category, &defaults.category),
            (&mut item.environment, &defaults.environment),
            (&mut item.method, &defaults.method),
        ] {
            if own.is_none() {
                own.clone_from(default);
            }
        }
        let matrix_of = item.matrix.as_ref().and(item.id.clone());
        for (row_id, row) in matrix::expand(item) {
            let id = format!("{suite}/{row_id}");
            if row_id.is_empty() || !taken.claim(ITEM, &id) {
                continue;
            }
            #[allow(
                clippy::expect_used,
                reason = "invariant: an item serializes to a JSON object"
            )]
            let mut attrs = serde_json::to_value(&row).expect("an item is JSON");
            if let Value::Object(map) = &mut attrs {
                map.remove("id");
                map.remove("variants");
                map.insert("suite".to_owned(), Value::from(suite));
                if let Some(of) = &matrix_of {
                    map.insert("matrix-of".to_owned(), Value::from(of.as_str()));
                }
            }
            let draft = Draft::new(&pointer, id, ITEM)
                .title(Some(row.title.clone()))
                .attrs(attrs)
                .variants(row.variants.clone());
            cx.add(file, draft.links(row.links.as_ref()));
        }
    }
}

/// [`basis::Docs`] over the workspace's [`DocIndex`]. The diagnostics of a
/// target whose outline failed are kept to be reported once.
struct Documents<'d> {
    docs: &'d dyn DocIndex,
    failed: RefCell<Vec<Diagnostics>>,
}

impl basis::Docs for Documents<'_> {
    fn lookup(&self, target: &str) -> basis::DocLookup<'_> {
        match self.docs.outline(target) {
            None => basis::DocLookup::Unknown,
            Some(Ok(outline)) => basis::DocLookup::Ready(outline),
            Some(Err(errors)) => {
                let reason = errors
                    .iter()
                    .map(|diagnostic| diagnostic.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                self.failed.borrow_mut().push(errors);
                basis::DocLookup::Unreadable(reason)
            }
        }
    }
}

/// A finding as a diagnostic at its file and pointer; `related` becomes the
/// hint `first defined at <file>:<line>` unless the finding has a hint.
fn place(cx: &CheckCx<'_>, files: &[(PathBuf, TestFile)], finding: &Finding) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(finding.code, finding.message.clone());
    if let Some(span) = cx.span_in_file(&files[finding.file].0, &finding.pointer) {
        diagnostic = diagnostic.with_span(span);
    }
    let hint = finding.hint.clone().or_else(|| {
        let (file, pointer) = finding.related.as_ref()?;
        let span: Span = cx.span_in_file(&files[*file].0, pointer)?;
        Some(format!(
            "first defined at {}:{}",
            slash_path(&span.file),
            span.line
        ))
    });
    match hint {
        Some(hint) => diagnostic.with_hint(hint),
        None => diagnostic,
    }
}

fn heading_json(at: &HeadingAt) -> Value {
    json!({"doc": at.doc, "heading": at.heading})
}

/// The computed attributes and the documents export lists (module docs).
fn computed(
    files: &[(PathBuf, TestFile)],
    validation: &Validation,
    docs: &dyn DocIndex,
    cx: &mut CheckCx<'_>,
) {
    for suite in &validation.suites {
        for target in &suite.documents {
            cx.use_document(target.as_str());
        }
        for row in suite.rows.iter().filter(|row| !row.id.is_empty()) {
            let resolved: Vec<Value> = row.basis.iter().map(heading_json).collect();
            cx.set_attr(
                &format!("{}/{}", suite.id, row.id),
                "basis-resolved",
                Value::Array(resolved),
            );
        }
        for referenced in &suite.environments {
            if let Some(at) = &referenced.reference
                && let Some(environment) = files[referenced.file]
                    .1
                    .environments
                    .as_ref()
                    .and_then(|list| list.get(referenced.index))
            {
                cx.set_attr(
                    &format!("{}/{}", suite.id, environment.id),
                    "reference-resolved",
                    heading_json(at),
                );
            }
        }
        for referenced in &suite.procedures {
            if let Some(at) = &referenced.reference
                && let Some(procedure) = files[referenced.file]
                    .1
                    .procedures
                    .as_ref()
                    .and_then(|list| list.get(referenced.index))
            {
                cx.set_attr(
                    &format!("{}/{}", suite.id, procedure.id),
                    "reference-resolved",
                    heading_json(at),
                );
            }
        }
        let rows: Vec<Value> = suite
            .coverage
            .iter()
            .map(|row| {
                let heading = match docs.outline(&row.doc) {
                    Some(Ok(outline)) => outline.headings.get(row.heading),
                    _ => None,
                };
                json!({
                    "doc": row.doc,
                    "heading": row.heading,
                    "number": heading.map_or("", |h| h.number.as_str()),
                    "text": heading.map_or("", |h| h.text.as_str()),
                    "status": row.status.as_str(),
                    "items": row.items,
                    "reason": row.reason,
                })
            })
            .collect();
        cx.set_attr(&suite.id, "coverage-rows", Value::Array(rows));
        let blocks: Vec<&types::Quality> = suite
            .files
            .iter()
            .filter_map(|&file| files[file].1.quality.as_ref())
            .collect();
        if !blocks.is_empty() {
            let marks: Vec<&types::Mark> = blocks.iter().flat_map(|q| &q.marks).collect();
            let axes: Vec<&types::Axis> = blocks.iter().flat_map(|q| &q.axes).collect();
            cx.set_attr(&suite.id, "quality", json!({"marks": marks, "axes": axes}));
        }
    }
}

/// `puzzle model ids` (spec section 14): gives every test item without an id
/// the next free `<area>-NNN` and rewrites the files. A file that cannot be
/// read or parsed returns `Err` and nothing is written. Items written as flow
/// mappings are refused (`E_MODEL_TEST_ID_FLOW`) in the returned report after
/// the other files are written.
pub(crate) fn assign_ids(
    workspace_root: &Path,
    suite: Option<&str>,
) -> Result<crate::IdsReport, Diagnostics> {
    let Some(opened) = source::open(workspace_root)? else {
        return Ok(crate::IdsReport {
            assigned: Vec::new(),
            diagnostics: Diagnostics::new(),
        });
    };
    let mut errors = opened.diagnostics;
    let mut files: Vec<(SourceFile, String)> = Vec::new();
    for (offset, path) in opened.sources.iter().enumerate() {
        let rel = source::relative(workspace_root, path);
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                errors.push(
                    Diagnostic::new(
                        codes::E_IO,
                        format!("cannot read {}: {error}", slash_path(&rel)),
                    )
                    .with_span(Span {
                        file: rel,
                        line: 1,
                        column: 1,
                    }),
                );
                continue;
            }
        };
        match SourceFile::from_text(rel, path.clone(), &text, offset + 1) {
            Ok(file) if format_is(&file.value, FORMAT) => files.push((file, text)),
            Ok(_) => {}
            Err(found) => errors.extend(found),
        }
    }
    if errors.has_errors() {
        return Err(errors);
    }
    let inputs: Vec<ids::IdsFile<'_>> = files
        .iter()
        .map(|(file, text)| ids::IdsFile {
            text,
            root: &file.value,
        })
        .collect();
    let outcome = ids::assign(&inputs, suite);
    for (index, text) in &outcome.rewritten {
        let file = &files[*index].0;
        if let Err(error) = std::fs::write(&file.path, text) {
            errors.push(Diagnostic::new(
                codes::E_IO,
                format!("cannot write {}: {error}", slash_path(&file.rel)),
            ));
        }
    }
    if errors.has_errors() {
        return Err(errors);
    }
    let mut diagnostics = Diagnostics::new();
    for finding in &outcome.findings {
        let mut diagnostic =
            files[finding.file]
                .0
                .diag(&finding.pointer, finding.code, finding.message.clone());
        if let Some(hint) = &finding.hint {
            diagnostic = diagnostic.with_hint(hint.clone());
        }
        diagnostics.push(diagnostic);
    }
    Ok(crate::IdsReport {
        assigned: outcome
            .assigned
            .into_iter()
            .map(|assigned| crate::Assigned {
                file: files[assigned.file].0.rel.clone(),
                line: assigned.line,
                id: assigned.id,
            })
            .collect(),
        diagnostics,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use puzzle_diag::codes;
    use serde_json::json;

    use crate::docs::{Outline, OutlineHeading};
    use crate::model::Rel;
    use crate::testing::{Ws, codes_and_lines, json};

    /// `spec`: `3. Power` > `3.1. Boot current`, `3.2. Rail tolerance`;
    /// `4. Network` > `4.1. Boot current`.
    pub(crate) fn spec() -> Outline {
        let headings = [
            (2, "3.", "Power", None),
            (3, "3.1.", "Boot current", Some(0)),
            (3, "3.2.", "Rail tolerance", Some(0)),
            (2, "4.", "Network", None),
            (3, "4.1.", "Boot current", Some(3)),
        ];
        Outline {
            title: "Sensor Gateway Specification".into(),
            headings: headings
                .iter()
                .map(|&(level, number, text, parent)| OutlineHeading {
                    level,
                    number: number.into(),
                    text: text.into(),
                    parent,
                    span: None,
                })
                .collect(),
        }
    }

    pub(crate) const DEFINITION: &str = "\
format: puzzle-test/v1
suite: sys
title: System test
product: Sensor Gateway
purpose: Verify the gateway.
documents: [spec]
scope:
  - doc: spec
    sections: ['3.']
categories:
  - {id: FUNC, tab: Functional, description: Behaviour.}
areas:
  - {id: PWR, label: Power}
  - {id: NET, label: Network}
methods:
  - {id: auto, label: Automated}
classes:
  - {id: normal}
  - {id: abnormal}
environments:
  - id: bench
    title: Bench
    reference: spec#Power
procedures:
  - id: P-RESET
    title: Reset the gateway
    steps: [Hold the button for 5 s.]
    reference: spec#Power > Boot current
";

    const ITEMS: &str = "\
format: puzzle-test/v1
suite: sys
defaults:
  category: FUNC
  method: auto
items:
  - id: PWR-001
    area: PWR
    environment: bench
    group: Boot
    title: Boot current
    class: normal
    summary: The current stays low.
    preconditions:
      - procedure: P-RESET
    steps: [Power on., Measure the current.]
    expected: [Below 40 mA.]
    basis: ['spec#Power > Boot current']
    requirements: [REQ-PWR-001]
    case: TC-PWR-001
  - id: PWR-002
    area: PWR
    group: Rails
    title: 'Rail at {volt} V, {load} load'
    class: normal
    summary: 'Runs at {volt} V.'
    steps: ['Set {volt} V with {load} load.']
    expected: [No reset.]
    basis: ['spec#Rail tolerance']
    requirements: [REQ-PWR-001]
    matrix:
      volt: ['30', '36']
      load: [lo]
  - id: PWR-003
    area: PWR
    group: Boot
    title: Old boot test
    class: normal
    summary: Replaced.
    steps: [Power on.]
    expected: [Boots.]
    requirements: [REQ-PWR-002]
    retired: Replaced by PWR-001
";

    const CASES: &str = "\
format: puzzle-test/v1
cases:
  - id: TC-PWR-001
    level: System
    category: Power
    input: Boot on the bench.
    expected: Below 40 mA.
    requirements: [REQ-PWR-001]
    priority: High
";

    const REQUIREMENTS: &str = "\
format: puzzle-requirements/v1
requirements:
  - {id: REQ-PWR-001, text: Low boot current.}
  - {id: REQ-PWR-002, text: Fast boot.}
";

    /// A clean suite: definition, items (one matrix, one retired), a case
    /// and the requirements they verify.
    pub(crate) fn clean() -> Ws {
        Ws::new(&[
            "requirements.yaml",
            "test/suite.yml",
            "test/items.yml",
            "test/cases.yaml",
        ])
        .file("model/requirements.yaml", REQUIREMENTS)
        .file("model/test/suite.yml", DEFINITION)
        .file("model/test/items.yml", ITEMS)
        .file("model/test/cases.yaml", CASES)
        .with_doc("spec", spec())
    }

    /// (code, line) sorted by line, then code.
    fn sorted(mut found: Vec<(&'static str, u32)>) -> Vec<(&'static str, u32)> {
        found.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
        found
    }

    #[test]
    fn elements_follow_the_files_and_carry_defaults_rows_and_links() {
        let ws = clean();
        let loaded = ws.load().unwrap();
        // The retired item verifies nothing, so REQ-PWR-002 is unverified.
        assert_eq!(
            codes_and_lines(&loaded.diagnostics),
            [(codes::W_MODEL_REQ_UNVERIFIED, 4)]
        );
        let model = &loaded.model;
        let ids: Vec<(&str, &str)> = model
            .elements()
            .iter()
            .map(|e| (e.id.as_str(), e.kind.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("REQ-PWR-001", "requirements.requirement"),
                ("REQ-PWR-002", "requirements.requirement"),
                ("sys", "test.suite"),
                ("sys/bench", "test.environment"),
                ("sys/P-RESET", "test.procedure"),
                ("sys/PWR-001", "test.item"),
                ("sys/PWR-002-30-lo", "test.item"),
                ("sys/PWR-002-36-lo", "test.item"),
                ("sys/PWR-003", "test.item"),
                ("TC-PWR-001", "test.case"),
            ]
        );
        let row = model.element("sys/PWR-002-36-lo").unwrap();
        assert_eq!(row.title.as_deref(), Some("Rail at 36 V, lo load"));
        assert_eq!(row.source.line, 21);
        assert_eq!(
            row.attrs,
            json(
                r#"{"area": "PWR", "category": "FUNC", "method": "auto", "group": "Rails",
                    "title": "Rail at 36 V, lo load", "class": "normal", "summary": "Runs at 36 V.",
                    "steps": ["Set 36 V with lo load."], "expected": ["No reset."],
                    "basis": ["spec#Rail tolerance"], "requirements": ["REQ-PWR-001"],
                    "suite": "sys", "matrix-of": "PWR-002",
                    "basis-resolved": [{"doc": "spec", "heading": 2}]}"#
            )
        );
        let links = |id: &str| -> Vec<(Rel, String)> {
            model
                .element(id)
                .unwrap()
                .links
                .iter()
                .map(|l| (l.rel, l.to.clone()))
                .collect()
        };
        assert_eq!(
            links("sys/PWR-001"),
            [
                (Rel::Verifies, "REQ-PWR-001".to_owned()),
                (Rel::Refines, "TC-PWR-001".to_owned())
            ]
        );
        assert!(links("sys/PWR-003").is_empty());
        assert_eq!(
            links("TC-PWR-001"),
            [(Rel::Verifies, "REQ-PWR-001".to_owned())]
        );
        let item = model.element("sys/PWR-001").unwrap();
        assert_eq!(item.attrs["environment"], "bench");
        assert_eq!(
            item.attrs["preconditions"],
            json!([{"procedure": "P-RESET"}])
        );
        assert_eq!(
            model.element("sys/PWR-003").unwrap().attrs["retired"],
            "Replaced by PWR-001"
        );
    }

    #[test]
    fn export_carries_the_computed_attributes_and_the_documents() {
        let ws = clean();
        let model = ws.model();
        let exported = crate::export(&model, ws.docs(), "0.0.0");
        let documents: Vec<&str> = exported["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["id"].as_str().unwrap())
            .collect();
        assert_eq!(documents, ["spec"]);
        let attrs = |id: &str| -> serde_json::Value {
            exported["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .unwrap()["attrs"]
                .clone()
        };
        assert_eq!(
            attrs("sys/PWR-001")["basis-resolved"],
            json!([{"doc": "spec", "heading": 1}])
        );
        assert_eq!(attrs("sys/PWR-003")["basis-resolved"], json!([]));
        assert_eq!(
            attrs("sys/bench")["reference-resolved"],
            json!({"doc": "spec", "heading": 0})
        );
        assert_eq!(
            attrs("sys/P-RESET")["reference-resolved"],
            json!({"doc": "spec", "heading": 1})
        );
        let suite = attrs("sys");
        assert_eq!(suite["title"], "System test");
        assert_eq!(suite["areas"][1]["id"], "NET");
        assert!(suite.get("quality").is_none());
        assert_eq!(
            suite["coverage-rows"],
            json!([
                {"doc": "spec", "heading": 0, "number": "3.", "text": "Power", "status": "item",
                 "items": ["PWR-001", "PWR-002-30-lo", "PWR-002-36-lo"], "reason": ""},
                {"doc": "spec", "heading": 1, "number": "3.1.", "text": "Boot current",
                 "status": "item", "items": ["PWR-001"], "reason": ""},
                {"doc": "spec", "heading": 2, "number": "3.2.", "text": "Rail tolerance",
                 "status": "item", "items": ["PWR-002-30-lo", "PWR-002-36-lo"], "reason": ""}
            ])
        );
    }

    #[test]
    fn a_second_suite_definition_is_reported_once() {
        let errors = Ws::new(&["test/*.yml"])
            .file("model/test/a.yml", DEFINITION)
            .file(
                "model/test/b.yml",
                "format: puzzle-test/v1\nsuite: sys\ntitle: Again\n",
            )
            .with_doc("spec", spec())
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_TEST_SUITE, 3)]);
    }

    #[test]
    fn item_rules_are_reported_where_they_are_written() {
        let items = "\
format: puzzle-test/v1
suite: sys
defaults:
  area: PWR
  category: FUNC
  method: auto
items:
  - id: PWR-01
    group: g
    title: t
    class: odd
    summary: s
    steps: [a]
    expected: [b]
    basis: ['spec', 'nope#X', 'spec#Missing', 'spec#Boot current']
    requirements: [REQ-NONE]
  - group: g
    title: t
    class: normal
    summary: 'Has {x}.'
    steps: [a]
    expected: [b]
  - id: PWR-002
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    quality: [speed]
  - id: PWR-002
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
";
        let errors = Ws::new(&["test/suite.yml", "test/items.yml"])
            .file("model/test/suite.yml", DEFINITION)
            .file("model/test/items.yml", items)
            .with_doc("spec", spec())
            .load()
            .unwrap_err();
        // No E_MODEL_TEST_COVERAGE: other errors exist. The duplicate id is
        // reported once (by the test rules, not again by the graph).
        assert_eq!(
            sorted(codes_and_lines(&errors)),
            [
                (codes::E_MODEL_ID_FORMAT, 8),
                (codes::E_MODEL_REF_UNKNOWN, 11),
                (codes::E_MODEL_BASIS_AMBIGUOUS, 15),
                (codes::E_MODEL_BASIS_DOC, 15),
                (codes::E_MODEL_BASIS_FORMAT, 15),
                (codes::E_MODEL_BASIS_NOT_FOUND, 15),
                (codes::E_MODEL_LINK_UNKNOWN, 16),
                (codes::E_MODEL_TEST_ID_MISSING, 17),
                (codes::E_MODEL_TEST_MATRIX, 20),
                (codes::E_MODEL_TEST_QUALITY, 30),
                (codes::E_MODEL_ID_DUPLICATE, 31),
            ]
        );
        let ambiguous = errors
            .iter()
            .find(|d| d.code == codes::E_MODEL_BASIS_AMBIGUOUS)
            .unwrap();
        assert!(ambiguous.message.contains("Power > Boot current"));
        assert!(ambiguous.message.contains("Network > Boot current"));
    }

    #[test]
    fn uncovered_sections_are_reported_at_the_scope_entry() {
        let items = "\
format: puzzle-test/v1
suite: sys
items:
  - id: PWR-001
    area: PWR
    category: FUNC
    method: auto
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    basis: ['spec#Power > Boot current']
";
        let errors = Ws::new(&["test/suite.yml", "test/items.yml"])
            .file("model/test/suite.yml", DEFINITION)
            .file("model/test/items.yml", items)
            .with_doc("spec", spec())
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_TEST_COVERAGE, 8),
                (codes::E_MODEL_TEST_COVERAGE, 8)
            ]
        );
        let messages: Vec<&str> = errors.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "Sensor Gateway Specification 3. Power has neither an item nor a coverage entry",
                "Sensor Gateway Specification 3.2. Rail tolerance has neither an item nor a coverage entry",
            ]
        );
    }

    #[test]
    fn a_considered_cell_without_items_is_a_warning() {
        let quality = "\
format: puzzle-test/v1
suite: sys
quality:
  marks:
    - {id: A, meaning: Automated}
    - {id: N, meaning: Not needed, none: true}
  axes:
    - {id: accuracy, group: Measurement, title: Accuracy}
  characteristics:
    - id: accuracy
      check: Error against the reference
      marks:
        PWR: A
        NET: A
";
        let items = ITEMS
            .replace("    case: TC-PWR-001\n", "    quality: [accuracy]\n")
            .replace("    matrix:\n", "    quality: [accuracy]\n    matrix:\n");
        let loaded = Ws::new(&[
            "requirements.yaml",
            "test/suite.yml",
            "test/items.yml",
            "test/quality.yml",
        ])
        .file("model/requirements.yaml", REQUIREMENTS)
        .file("model/test/suite.yml", DEFINITION)
        .file("model/test/items.yml", &items)
        .file("model/test/quality.yml", quality)
        .with_doc("spec", spec())
        .load()
        .unwrap();
        assert_eq!(
            sorted(codes_and_lines(&loaded.diagnostics)),
            [
                (codes::W_MODEL_REQ_UNVERIFIED, 4),
                (codes::W_MODEL_TEST_QUALITY_GAP, 14)
            ]
        );
        let characteristic = loaded.model.element("sys/accuracy").unwrap();
        assert_eq!(characteristic.kind, "test.characteristic");
        assert_eq!(
            characteristic.attrs["marks"],
            json!({"PWR": "A", "NET": "A"})
        );
        assert_eq!(
            loaded.model.element("sys").unwrap().attrs["quality"],
            json!({
                "marks": [{"id": "A", "meaning": "Automated"},
                          {"id": "N", "meaning": "Not needed", "none": true}],
                "axes": [{"id": "accuracy", "group": "Measurement", "title": "Accuracy"}]
            })
        );
    }

    #[test]
    fn a_file_that_fails_its_schema_stops_the_test_rules() {
        let errors = Ws::new(&["test/suite.yml", "test/items.yml", "test/bad.yml"])
            .file("model/test/suite.yml", DEFINITION)
            .file(
                "model/test/items.yml",
                "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {group: g, title: t, class: odd, summary: s, steps: [a], expected: [b]}\n",
            )
            .file("model/test/bad.yml", "format: puzzle-test/v1\nsuite: sys\ncolour: red\n")
            .with_doc("spec", spec())
            .load()
            .unwrap_err();
        assert_eq!(
            errors.iter().map(|d| d.code).collect::<Vec<_>>(),
            [codes::E_MODEL_SCHEMA]
        );
    }

    const IDS_INDEX: &str = "format: puzzle-model/v1\nid: sg\ntitle: SG\nsources:\n  - test/suite.yml\n  - test/items.yml\n";

    const IDS_ITEMS: &str = "\
format: puzzle-test/v1
suite: sys
defaults:
  area: PWR
items:
  - id: PWR-004
    group: a
  - group: b
    title: t
  -
    # note
    group: c
";

    #[test]
    fn ids_are_inserted_after_the_largest_number() {
        let ws = Ws::new(&[])
            .file("model/index.yaml", IDS_INDEX)
            .file("model/test/suite.yml", DEFINITION)
            .file("model/test/items.yml", IDS_ITEMS);
        let report = super::assign_ids(ws.root(), None).unwrap();
        assert!(report.diagnostics.is_empty());
        let found: Vec<(String, u32, &str)> = report
            .assigned
            .iter()
            .map(|a| (puzzle_diag::slash_path(&a.file), a.line, a.id.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("model/test/items.yml".to_owned(), 8, "PWR-005"),
                ("model/test/items.yml".to_owned(), 13, "PWR-006"),
            ]
        );
        assert_eq!(
            std::fs::read_to_string(ws.root().join("model/test/items.yml")).unwrap(),
            "\
format: puzzle-test/v1
suite: sys
defaults:
  area: PWR
items:
  - id: PWR-004
    group: a
  - id: PWR-005
    group: b
    title: t
  -
    # note
    id: PWR-006
    group: c
"
        );
        // Another suite is left alone.
        assert!(
            super::assign_ids(ws.root(), Some("lab"))
                .unwrap()
                .assigned
                .is_empty()
        );
    }

    #[test]
    fn a_flow_item_is_refused_and_the_others_are_numbered() {
        let ws = Ws::new(&[])
            .file("model/index.yaml", IDS_INDEX)
            .file("model/test/suite.yml", DEFINITION)
            .file(
                "model/test/items.yml",
                "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {area: PWR, group: a}\n  - area: PWR\n    group: b\n",
            );
        let report = super::assign_ids(ws.root(), None).unwrap();
        assert_eq!(
            codes_and_lines(&report.diagnostics),
            [(codes::E_MODEL_TEST_ID_FLOW, 4)]
        );
        assert_eq!(
            report
                .assigned
                .iter()
                .map(|a| (puzzle_diag::slash_path(&a.file), a.line, a.id.as_str()))
                .collect::<Vec<_>>(),
            [("model/test/items.yml".to_owned(), 5, "PWR-001")]
        );
        assert_eq!(
            std::fs::read_to_string(ws.root().join("model/test/items.yml")).unwrap(),
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {area: PWR, group: a}\n  - id: PWR-001\n    area: PWR\n    group: b\n"
        );
    }

    #[test]
    fn a_file_that_fails_to_parse_prevents_every_write() {
        let items = "format: puzzle-test/v1\nsuite: sys\nitems:\n  - area: PWR\n    group: b\n";
        let broken = "format: puzzle-test/v1\nsuite: sys\nitems: [\n";
        let ws = Ws::new(&[])
            .file(
                "model/index.yaml",
                "format: puzzle-model/v1\nid: sg\ntitle: SG\nsources:\n  - test/suite.yml\n  - test/items.yml\n  - test/broken.yml\n",
            )
            .file("model/test/suite.yml", DEFINITION)
            .file("model/test/items.yml", items)
            .file("model/test/broken.yml", broken);
        let errors = super::assign_ids(ws.root(), None).unwrap_err();
        assert_eq!(
            errors.iter().map(|d| d.code).collect::<Vec<_>>(),
            [codes::E_MODEL_PARSE]
        );
        assert_eq!(
            std::fs::read_to_string(ws.root().join("model/test/items.yml")).unwrap(),
            items
        );
        assert_eq!(
            std::fs::read_to_string(ws.root().join("model/test/broken.yml")).unwrap(),
            broken
        );
    }

    #[test]
    fn item_links_are_validated_once_per_source_item_even_without_an_element() {
        let requirements = "\
format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-001
    text: A requirement.
";
        let items = "\
format: puzzle-test/v1
suite: sys
defaults:
  category: FUNC
  method: auto
items:
  - area: PWR
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    requirements: [REQ-NONE]
    case: TC-NONE
  - id: PWR-001
    area: PWR
    group: g
    title: 't {v}'
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    requirements: [REQ-NONE]
    case: TC-NONE
    matrix:
      v: ['1', '2']
  - id: PWR-001
    area: PWR
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    requirements: [TC-PWR-001]
    case: REQ-PWR-001
";
        let errors = Ws::new(&[
            "requirements.yaml",
            "test/suite.yml",
            "test/items.yml",
            "test/cases.yaml",
        ])
        .file("model/requirements.yaml", requirements)
        .file("model/test/suite.yml", DEFINITION)
        .file("model/test/items.yml", items)
        .file("model/test/cases.yaml", CASES)
        .with_doc("spec", spec())
        .load()
        .unwrap_err();
        assert_eq!(
            sorted(codes_and_lines(&errors)),
            [
                (codes::E_MODEL_TEST_ID_MISSING, 7),
                (codes::E_MODEL_LINK_UNKNOWN, 14),
                (codes::E_MODEL_LINK_UNKNOWN, 15),
                (codes::E_MODEL_LINK_UNKNOWN, 24),
                (codes::E_MODEL_LINK_UNKNOWN, 25),
                (codes::E_MODEL_ID_DUPLICATE, 28),
                (codes::E_MODEL_LINK_KIND, 36),
                (codes::E_MODEL_LINK_KIND, 37),
            ]
        );
    }

    #[test]
    fn missing_coverage_waits_for_every_domain() {
        let items = "\
format: puzzle-test/v1
suite: sys
items:
  - id: PWR-001
    area: PWR
    category: FUNC
    method: auto
    group: g
    title: t
    class: normal
    summary: s
    steps: [a]
    expected: [b]
    basis: ['spec#Power > Boot current']
";
        let events = "\
format: puzzle-events/v1
events:
  - {id: first, code: 0x10, title: First, severity: error, source: sensor.sht40}
  - {id: second, code: \"0x10\", title: Second, severity: warning, source: sensor.sht40}
";
        let errors = Ws::new(&["test/suite.yml", "test/items.yml", "events.yaml"])
            .file("model/test/suite.yml", DEFINITION)
            .file("model/test/items.yml", items)
            .file("model/events.yaml", events)
            .with_element("sensor.sht40", "software.component", &[])
            .with_doc("spec", spec())
            .load()
            .unwrap_err();
        let found = codes_and_lines(&errors);
        assert!(
            found
                .iter()
                .any(|&(code, _)| code == codes::E_MODEL_EVENT_CODE),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .all(|&(code, _)| code != codes::E_MODEL_TEST_COVERAGE),
            "{found:?}"
        );
    }
}
