//! Typed shape of a `puzzle-test/v1` file and the findings the test domain
//! reports.
//!
//! Entry points:
//! - [`TestFile`]: one file, deserialized from the JSON value that remains
//!   after the common loader stripped `x-` keys and checked the JSON Schema
//!   (`schemars::schema_for!(TestFile)` is the schema of the format).
//! - [`Item`], [`Environment`], [`Procedure`], [`CoverageEntry`], [`Quality`],
//!   [`TestCase`] and the suite-definition entries: the nested blocks.
//! - [`Finding`]: a diagnostic positioned by file index and JSON Pointer; the
//!   integration turns the pointer into a line and column.
//!
//! Every struct rejects unknown keys and spells keys in kebab-case. Optional
//! keys are `Option` and are left out again when serialized, so an item
//! serializes back to the keys it was written with (export uses that for the
//! element attrs; `links` is never serialized, it becomes element links).
//!
//! The JSON value a file is read from has sorted mappings, so after
//! deserializing, [`TestFile::restore_order`] puts the mappings whose order
//! matters (`matrix`, characteristic `marks`) back in written order.

use std::borrow::Cow;

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::domains::Links;
use crate::yaml::Positions;

/// One `puzzle-test/v1` file. Any combination of the blocks may appear;
/// `suite` is required unless the file holds only `cases`
/// ([`super::validate::check_shape`]). The suite-definition keys (`title` to
/// `id-pattern`) belong to the one file of a suite that has `title`.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct TestFile {
    #[schemars(extend("const" = "puzzle-test/v1"))]
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub suite: Option<String>,

    // ---- suite definition
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub product: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub purpose: Option<String>,
    /// Build targets that `basis`, `reference` and `scope[].doc` may name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub documents: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Vec<ScopeEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub categories: Option<Vec<Category>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub areas: Option<Vec<Area>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub methods: Option<Vec<Method>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub classes: Option<Vec<Class>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusions: Option<Vec<Exclusion>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<Vec<Profile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlinked_label: Option<String>,
    /// Item-id regex; `{area}` stands for the escaped area id. Default
    /// [`DEFAULT_ID_PATTERN`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub id_pattern: Option<String>,

    // ---- any file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<Defaults>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environments: Option<Vec<Environment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedures: Option<Vec<Procedure>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Vec<CoverageEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Item>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cases: Option<Vec<TestCase>>,
}

/// The id pattern used when the suite sets no `id-pattern`.
pub(crate) const DEFAULT_ID_PATTERN: &str = r"{area}-\d{3}";

/// The suite-definition keys other than `title`, as spelled in the file.
pub(crate) const DEFINITION_KEYS: &[&str] = &[
    "product",
    "purpose",
    "documents",
    "scope",
    "categories",
    "areas",
    "methods",
    "classes",
    "exclusions",
    "profiles",
    "unlinked-label",
    "id-pattern",
];

impl TestFile {
    /// The suite-definition keys (other than `title`) this file sets, in
    /// [`DEFINITION_KEYS`] order.
    pub(crate) fn definition_keys(&self) -> impl Iterator<Item = &'static str> + '_ {
        let set = [
            self.product.is_some(),
            self.purpose.is_some(),
            self.documents.is_some(),
            self.scope.is_some(),
            self.categories.is_some(),
            self.areas.is_some(),
            self.methods.is_some(),
            self.classes.is_some(),
            self.exclusions.is_some(),
            self.profiles.is_some(),
            self.unlinked_label.is_some(),
            self.id_pattern.is_some(),
        ];
        DEFINITION_KEYS
            .iter()
            .zip(set)
            .filter_map(|(key, set)| set.then_some(*key))
    }

    /// Puts `items[].matrix` and `quality.characteristics[].marks` in the
    /// order they are written in the file `positions` belong to.
    pub(crate) fn restore_order(&mut self, positions: &Positions) {
        for (index, item) in self.items.iter_mut().flatten().enumerate() {
            item.restore_order(positions, &format!("/items/{index}"));
        }
        if let Some(quality) = &mut self.quality {
            for (index, characteristic) in quality.characteristics.iter_mut().enumerate() {
                if let Some(marks) = &mut characteristic.marks {
                    written_order(
                        marks,
                        positions.keys_in_order(&format!("/quality/characteristics/{index}/marks")),
                    );
                }
            }
        }
    }

    /// True when the file carries nothing but `format`, `cases` and possibly
    /// `suite`: such a file needs no `suite`.
    pub(crate) fn is_cases_only(&self) -> bool {
        self.title.is_none()
            && self.definition_keys().next().is_none()
            && self.defaults.is_none()
            && self.environments.is_none()
            && self.procedures.is_none()
            && self.coverage.is_none()
            && self.quality.is_none()
            && self.items.is_none()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct ScopeEntry {
    #[schemars(length(min = 1))]
    pub doc: String,
    #[schemars(length(min = 1), inner(length(min = 1)))]
    pub sections: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Category {
    #[schemars(length(min = 1))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub tab: String,
    #[schemars(length(min = 1))]
    pub description: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Area {
    #[schemars(pattern(r"^[A-Z][A-Z0-9]{1,9}$"))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub label: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Method {
    #[schemars(length(min = 1))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub label: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Class {
    #[schemars(length(min = 1))]
    pub id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Exclusion {
    #[schemars(length(min = 1))]
    pub tag: String,
    #[schemars(length(min = 1))]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Profile {
    #[schemars(pattern(r"^[A-Za-z0-9][A-Za-z0-9._-]*$"))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub label: String,
    #[serde(default)]
    pub exclusions: Vec<Exclusion>,
}

/// File-local fallbacks for the four item keys of the same name.
#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Defaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub method: Option<String>,
}

/// One test item (`items[]`). `group`, `title`, `class`, `summary`, `steps`
/// and `expected` are required; `area`, `category` and `method` are required
/// after [`Defaults`] are applied.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Item {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub method: Option<String>,
    pub group: String,
    pub title: String,
    pub class: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preconditions: Option<Vec<Precondition>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub after: Option<String>,
    #[schemars(length(min = 1))]
    pub steps: Vec<String>,
    #[schemars(length(min = 1))]
    pub expected: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub basis: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub requirements: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub case: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1), inner(length(min = 1)))]
    pub quality: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counterpart: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remark: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy: Option<Legacy>,
    /// Key order is the expansion order ([`super::matrix`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "matrix_schema")]
    pub matrix: Option<IndexMap<String, Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub retired: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub links: Option<Links>,
}

impl Item {
    /// Puts `matrix` in the order written at `pointer` (the item's node).
    pub(crate) fn restore_order(&mut self, positions: &Positions, pointer: &str) {
        if let Some(matrix) = &mut self.matrix {
            written_order(
                matrix,
                positions.keys_in_order(&format!("{pointer}/matrix")),
            );
        }
    }
}

/// Reorders `map` to `keys` (the written order); keys `keys` does not name
/// keep their relative order after the named ones.
fn written_order<V>(map: &mut IndexMap<String, V>, keys: &[String]) {
    let rank = |key: &String| keys.iter().position(|k| k == key).unwrap_or(keys.len());
    map.sort_by(|a, _, b, _| rank(a).cmp(&rank(b)));
}

/// Schema of `matrix`: at least one key, each a list of at least one string
/// (numbers must be quoted).
fn matrix_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": ["object", "null"],
        "minProperties": 1,
        "additionalProperties": {
            "type": "array",
            "minItems": 1,
            "items": {"type": "string"}
        }
    })
}

/// One entry of an item's `preconditions`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum Precondition {
    Text(String),
    Procedure(ProcedureRef),
}

/// `{procedure: <id>}` inside `preconditions`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct ProcedureRef {
    #[schemars(length(min = 1))]
    pub procedure: String,
}

/// `legacy`: former numbers, kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum Legacy {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Environment {
    #[schemars(length(min = 1))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub extends: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<EnvironmentTable>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preconditions: Option<EnvironmentPreconditions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct EnvironmentTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct EnvironmentPreconditions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<Vec<String>>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Procedure {
    #[schemars(pattern(r"^P-[A-Z0-9-]+$"))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub title: String,
    #[schemars(length(min = 1))]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub links: Option<Links>,
}

/// `coverage[]`: a section accounted for without an item.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct CoverageEntry {
    #[schemars(length(min = 1))]
    pub basis: String,
    pub status: CoverageStatus,
    #[schemars(length(min = 1))]
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub items: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CoverageStatus {
    Excluded,
    Elsewhere,
}

/// `quality`: lists of several files of a suite are concatenated in load
/// order.
#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Quality {
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub axes: Vec<Axis>,
    #[serde(default)]
    pub characteristics: Vec<Characteristic>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Mark {
    #[schemars(length(min = 1))]
    pub id: String,
    pub meaning: String,
    /// The "not considered" kind of mark.
    #[serde(default, skip_serializing_if = "is_false")]
    pub none: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Axis {
    #[schemars(length(min = 1))]
    pub id: String,
    pub group: String,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Characteristic {
    /// An axis id.
    #[schemars(length(min = 1))]
    pub id: String,
    pub check: String,
    /// Area id → mark id, in written order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<std::collections::BTreeMap<String, String>>")]
    pub marks: Option<IndexMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub links: Option<Links>,
}

/// `cases[]`: a test-design case. Ids are model-wide, not suite-scoped.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct TestCase {
    #[schemars(length(min = 1))]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    /// Requirement ids; `verifies` links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(inner(length(min = 1)))]
    pub requirements: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub links: Option<Links>,
}

/// A diagnostic of the test domain.
///
/// `file` indexes the file list the entry point received; `pointer` is a JSON
/// Pointer into that file's value (`/items/3/area`), resolved to a position by
/// the integration. `related` names another place (the first definition of a
/// duplicate) the integration may print as the hint's location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub code: &'static str,
    pub message: String,
    pub file: usize,
    pub pointer: String,
    pub hint: Option<String>,
    pub related: Option<(usize, String)>,
    pub warning: bool,
}

impl Finding {
    pub(crate) fn error(
        code: &'static str,
        file: usize,
        pointer: String,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            file,
            pointer,
            hint: None,
            related: None,
            warning: false,
        }
    }

    pub(crate) fn warning(
        code: &'static str,
        file: usize,
        pointer: String,
        message: impl Into<String>,
    ) -> Self {
        Self {
            warning: true,
            ..Self::error(code, file, pointer, message)
        }
    }

    #[must_use]
    pub(crate) fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    #[must_use]
    pub(crate) fn with_related(mut self, file: usize, pointer: String) -> Self {
        self.related = Some((file, pointer));
        self
    }
}

/// Escapes one JSON Pointer reference token (`~` → `~0`, `/` → `~1`).
pub(crate) fn escape_token(token: &str) -> Cow<'_, str> {
    if token.contains(['~', '/']) {
        Cow::Owned(token.replace('~', "~0").replace('/', "~1"))
    } else {
        Cow::Borrowed(token)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Reads a file the way the loader does: strict YAML (`N`, `y` and `on`
    /// are strings), then written key order restored.
    pub(crate) fn parse(yaml: &str) -> Result<TestFile, serde_json::Error> {
        let parsed = crate::yaml::parse(yaml).unwrap();
        let mut file: TestFile = serde_json::from_value(parsed.value)?;
        file.restore_order(&parsed.positions);
        Ok(file)
    }

    #[test]
    fn an_items_file_reads_with_two_header_lines() {
        let file = parse(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - id: PWR-001\n    area: PWR\n    category: func\n    method: manual\n    group: Boot\n    title: Power on\n    class: normal\n    summary: The unit starts.\n    preconditions:\n      - Mains connected\n      - procedure: P-RESET\n    steps: [Press the switch]\n    expected: [LED lights]\n    legacy: [A-1, A-2]\n    matrix: {volt: ['5', '12'], mode: [a]}\n",
        )
        .unwrap();
        let item = &file.items.as_ref().unwrap()[0];
        assert_eq!(
            item.preconditions.as_deref().unwrap(),
            [
                Precondition::Text("Mains connected".into()),
                Precondition::Procedure(ProcedureRef {
                    procedure: "P-RESET".into()
                })
            ]
        );
        assert_eq!(
            item.legacy,
            Some(Legacy::Many(vec!["A-1".into(), "A-2".into()]))
        );
        let keys: Vec<_> = item.matrix.as_ref().unwrap().keys().collect();
        assert_eq!(keys, ["volt", "mode"]);
        assert!(!file.is_cases_only());
    }

    #[test]
    fn unknown_item_key_is_rejected() {
        let error = parse(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {group: g, title: t, class: c, summary: s, steps: [a], expected: [b], colour: red}\n",
        );
        assert!(error.is_err());
    }

    #[test]
    fn a_cases_only_file_needs_no_suite() {
        let file = parse(
            "format: puzzle-test/v1\ncases:\n  - id: TC-PWR-001\n    requirements: [REQ-PWR-001]\n",
        )
        .unwrap();
        assert!(file.is_cases_only());
        assert!(file.suite.is_none());
    }

    #[test]
    fn serialization_keeps_only_written_keys_in_kebab_case() {
        let file = parse(
            "format: puzzle-test/v1\nsuite: sys\nunlinked-label: Reference\nquality:\n  marks: [{id: A, meaning: new}, {id: N, meaning: none, none: true}]\n",
        )
        .unwrap();
        let value = serde_json::to_value(&file).unwrap();
        assert_eq!(value["unlinked-label"], "Reference");
        assert!(value.get("items").is_none());
        assert!(value["quality"]["marks"][0].get("none").is_none());
        assert_eq!(value["quality"]["marks"][1]["none"], true);
    }

    #[test]
    fn pointer_tokens_are_escaped() {
        assert_eq!(escape_token("a/b~c"), "a~1b~0c");
        assert_eq!(escape_token("PWR"), "PWR");
    }
}
