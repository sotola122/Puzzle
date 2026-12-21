//! The JSON for tools and agents (spec section 13): `export` (the whole
//! model) and `show` (one element and its neighbourhood).

use std::collections::{BTreeMap, VecDeque};

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::docs::DocIndex;
use crate::model::{Element, Model, Rel};

pub(crate) const FORMAT: &str = "puzzle-model-export/v1";

/// The export of a model.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[schemars(title = "Puzzle model export (puzzle-model-export/v1)")]
struct Export {
    /// `puzzle-model-export/v1`.
    format: String,
    /// The Puzzle version that wrote the export.
    puzzle: String,
    model: ModelInfo,
    /// The documents the model refers to (test basis, references, coverage
    /// scope), with every heading. Indexes into `headings` are what
    /// `basis-resolved`, `reference-resolved` and `coverage-rows` hold.
    documents: Vec<Document>,
    /// Every element, in load order.
    elements: Vec<ExportElement>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ModelInfo {
    id: String,
    title: String,
    variants: Vec<VariantInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct VariantInfo {
    id: String,
    title: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Document {
    /// The build target id.
    id: String,
    /// The document title (its first H1).
    title: String,
    headings: Vec<Heading>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Heading {
    index: usize,
    level: u8,
    /// The printed number (`7.4.1.`); empty when the level is not numbered.
    number: String,
    /// The heading text without a number written in the source.
    text: String,
    /// The index of the nearest shallower heading before this one.
    parent: Option<usize>,
}

/// One element.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ExportElement {
    id: String,
    /// `<domain>.<type>`.
    kind: String,
    title: Option<String>,
    /// The variants the element applies to; `null` is every variant.
    variants: Option<Vec<String>>,
    source: Source,
    /// The element's fields under their YAML key names.
    attrs: Map<String, Value>,
    links: Vec<LinkOut>,
    linked_from: Vec<LinkIn>,
    /// The element's `x-` keys.
    extensions: Map<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Source {
    /// Relative to the workspace root, `/`-separated.
    file: String,
    line: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct LinkOut {
    rel: Rel,
    to: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct LinkIn {
    rel: Rel,
    from: String,
}

/// The `show` result.
#[derive(Debug, Serialize)]
struct Show {
    root: String,
    elements: Vec<ExportElement>,
}

#[allow(
    clippy::expect_used,
    reason = "invariant: the export types serialize to JSON"
)]
fn to_json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("the export serializes to JSON")
}

fn element(model: &Model, element: &Element) -> ExportElement {
    ExportElement {
        id: element.id.clone(),
        kind: element.kind.clone(),
        title: element.title.clone(),
        variants: element.variants.clone(),
        source: Source {
            file: puzzle_diag::slash_path(&element.source.file),
            line: element.source.line,
        },
        attrs: match &element.attrs {
            Value::Object(map) => map.clone(),
            _ => Map::new(),
        },
        links: element
            .links
            .iter()
            .map(|link| LinkOut {
                rel: link.rel,
                to: link.to.clone(),
            })
            .collect(),
        linked_from: model
            .incoming(&element.id)
            .map(|(rel, from)| LinkIn {
                rel,
                from: from.id.clone(),
            })
            .collect(),
        extensions: element.extensions.clone(),
    }
}

pub(crate) fn export(model: &Model, docs: &dyn DocIndex, puzzle_version: &str) -> Value {
    let documents = model
        .documents
        .iter()
        .filter_map(|target| {
            let outline = docs.outline(target)?.ok()?;
            Some(Document {
                id: target.clone(),
                title: outline.title.clone(),
                headings: outline
                    .headings
                    .iter()
                    .enumerate()
                    .map(|(index, heading)| Heading {
                        index,
                        level: heading.level,
                        number: heading.number.clone(),
                        text: heading.text.clone(),
                        parent: heading.parent,
                    })
                    .collect(),
            })
        })
        .collect();
    to_json(&Export {
        format: FORMAT.to_owned(),
        puzzle: puzzle_version.to_owned(),
        model: ModelInfo {
            id: model.id.clone(),
            title: model.title.clone(),
            variants: model
                .variants
                .iter()
                .map(|variant| VariantInfo {
                    id: variant.id.clone(),
                    title: variant.title.clone(),
                })
                .collect(),
        },
        documents,
        elements: model.elements.iter().map(|e| element(model, e)).collect(),
    })
}

/// The element `id` and every element reachable from it within `depth` steps
/// over outgoing and incoming links, in load order.
pub(crate) fn show(model: &Model, id: &str, depth: u32) -> Option<Value> {
    let start = model.index_of(id)?;
    let mut distance: BTreeMap<usize, u32> = BTreeMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(index) = queue.pop_front() {
        let here = distance[&index];
        if here >= depth {
            continue;
        }
        let current = &model.elements[index];
        let neighbours = current
            .links
            .iter()
            .filter_map(|link| model.index_of(&link.to))
            .chain(model.incoming[index].iter().map(|&(_, from)| from));
        for next in neighbours {
            if let std::collections::btree_map::Entry::Vacant(slot) = distance.entry(next) {
                slot.insert(here + 1);
                queue.push_back(next);
            }
        }
    }
    Some(to_json(&Show {
        root: id.to_owned(),
        elements: distance
            .keys()
            .map(|&index| element(model, &model.elements[index]))
            .collect(),
    }))
}

/// The JSON Schema of `export`.
pub(crate) fn schema() -> Value {
    let generator = SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator();
    let mut schema = crate::schema::to_value(generator.into_root_schema_for::<Export>());
    schema["properties"]["format"] = serde_json::json!({ "const": FORMAT });
    schema
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docs::{Outline, OutlineHeading};
    use crate::testing::Ws;
    use serde_json::json;

    fn ws() -> Ws {
        Ws::new(&["requirements.yaml"])
            .variants(&["std"])
            .file(
                "model/requirements.yaml",
                "\
format: puzzle-requirements/v1
requirements:
  - {id: REQ-PWR-001, text: A, x-owner: power}
  - {id: REQ-PWR-002, text: B, variants: [std], links: {refines: [REQ-PWR-001]}}
  - {id: REQ-PWR-003, text: C, links: {refines: [REQ-PWR-002]}}
",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .with_doc(
                "spec",
                Outline {
                    title: "Sensor Gateway Specification".into(),
                    headings: vec![
                        OutlineHeading {
                            level: 2,
                            number: "1.".into(),
                            text: "Power".into(),
                            parent: None,
                            span: None,
                        },
                        OutlineHeading {
                            level: 3,
                            number: "1.1.".into(),
                            text: "Start".into(),
                            parent: Some(0),
                            span: None,
                        },
                    ],
                },
            )
    }

    #[test]
    fn export_has_the_documented_shape_and_matches_its_schema() {
        let ws = ws();
        let mut model = ws.model();
        model.documents.insert("spec".into());
        let out = export(&model, ws.docs(), "0.2.0");
        assert_eq!(out["format"], "puzzle-model-export/v1");
        assert_eq!(out["puzzle"], "0.2.0");
        assert_eq!(
            out["model"],
            json!({"id": "sensor-gateway", "title": "Sensor Gateway", "variants": [{"id": "std", "title": "STD"}]})
        );
        assert_eq!(
            out["documents"],
            json!([{"id": "spec", "title": "Sensor Gateway Specification", "headings": [
                {"index": 0, "level": 2, "number": "1.", "text": "Power", "parent": null},
                {"index": 1, "level": 3, "number": "1.1.", "text": "Start", "parent": 0}
            ]}])
        );
        assert_eq!(
            out["elements"][0],
            json!({
                "id": "REQ-PWR-001", "kind": "requirements.requirement", "title": "A", "variants": null,
                "source": {"file": "model/requirements.yaml", "line": 3},
                "attrs": {"text": "A", "status": "approved"},
                "links": [],
                "linked-from": [{"rel": "refines", "from": "REQ-PWR-002"}, {"rel": "verifies", "from": "sys/PWR-001"}],
                "extensions": {"x-owner": "power"}
            })
        );
        assert_eq!(
            out["elements"][1]["links"],
            json!([{"rel": "refines", "to": "REQ-PWR-001"}])
        );
        let validator = jsonschema::draft202012::new(&schema()).unwrap();
        let errors: Vec<String> = validator.iter_errors(&out).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn documents_lists_only_the_registered_targets() {
        let ws = ws();
        let out = export(&ws.model(), ws.docs(), "0.2.0");
        assert_eq!(out["documents"], json!([]));
    }

    #[test]
    fn show_follows_links_both_ways_to_the_depth() {
        let model = ws().model();
        let ids = |value: Value| -> Vec<String> {
            value["elements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["id"].as_str().unwrap().to_owned())
                .collect()
        };
        let one = show(&model, "REQ-PWR-002", 1).unwrap();
        assert_eq!(one["root"], "REQ-PWR-002");
        assert_eq!(ids(one), ["REQ-PWR-001", "REQ-PWR-002", "REQ-PWR-003"]);
        assert_eq!(
            ids(show(&model, "REQ-PWR-003", 1).unwrap()),
            ["REQ-PWR-002", "REQ-PWR-003"]
        );
        assert_eq!(
            ids(show(&model, "REQ-PWR-003", 3).unwrap()),
            ["REQ-PWR-001", "REQ-PWR-002", "REQ-PWR-003", "sys/PWR-001"]
        );
        assert_eq!(
            ids(show(&model, "REQ-PWR-003", 0).unwrap()),
            ["REQ-PWR-003"]
        );
        assert!(show(&model, "REQ-NONE", 1).is_none());
    }
}
