//! The domains (file formats) of the model and the contexts they work in.
//!
//! A domain is one module with a unit struct implementing [`Domain`], listed
//! once in [`DOMAINS`]. `load` turns one file into elements; `check` runs once
//! every file is loaded and the ID table and links are validated.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, Span};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::docs::DocIndex;
use crate::model::{Element, Link, Meta, Model, Rel};
use crate::source::SourceFile;

pub(crate) mod events;
pub(crate) mod glossary;
pub(crate) mod hardware;
pub(crate) mod hazards;
pub(crate) mod memory;
pub(crate) mod parameters;
pub(crate) mod protocol;
pub(crate) mod records;
pub(crate) mod requirements;
pub(crate) mod software;
pub(crate) mod test;

pub(crate) trait Domain: Sync {
    /// The domain name: `hardware`, the `<domain>` of `puzzle-<domain>/v1`
    /// and of element kinds.
    fn name(&self) -> &'static str;
    /// Whether this domain reads a file whose root mapping is `root`: the
    /// `format` value, or the `openapi`/`asyncapi` key.
    fn detects(&self, root: &Value) -> bool;
    /// The JSON Schema every file of this domain is checked against before
    /// `load` (after `x-` keys are removed).
    fn schema(&self) -> Value;
    /// Adds the elements (and per-file diagnostics) of one file.
    fn load(&self, file: &SourceFile, cx: &mut LoadCx);
    /// Rules that need the whole model. Runs after the ID table, links and
    /// variants are validated, also when earlier phases found errors (rules
    /// that must wait for an error-free model use `CheckCx::defer`).
    fn check(&self, _model: &Model, _docs: &dyn DocIndex, _cx: &mut CheckCx<'_>) {}
    /// Whether the text hygiene checks (`E_MODEL_RADICAL`, `E_MODEL_TODO`)
    /// apply to this domain's files. False for `OpenAPI` and `AsyncAPI`.
    fn text_checked(&self) -> bool {
        true
    }
}

/// Every domain. A new domain is one module and one line here.
pub(crate) static DOMAINS: &[&dyn Domain] = &[
    &requirements::Requirements,
    &test::Test,
    &hardware::Hardware,
    &software::Software,
    &memory::Memory,
    &protocol::Protocol,
    &parameters::Parameters,
    &events::Events,
    &glossary::Glossary,
    &hazards::Hazards,
    &records::Records,
];

pub(crate) fn find(name: &str) -> Option<&'static dyn Domain> {
    DOMAINS.iter().copied().find(|domain| domain.name() == name)
}

/// The domain that reads a file whose root is `root`.
pub(crate) fn detect(root: &Value) -> Option<&'static dyn Domain> {
    DOMAINS.iter().copied().find(|domain| domain.detects(root))
}

/// `root` is a mapping whose `format` is `format`.
pub(crate) fn format_is(root: &Value, format: &str) -> bool {
    root.get("format").and_then(Value::as_str) == Some(format)
}

/// The `links:` mapping every Puzzle-format element may carry. Unknown link
/// kinds fail the schema (`additionalProperties: false`).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Links {
    #[serde(default)]
    pub(crate) verifies: Vec<String>,
    #[serde(default)]
    pub(crate) satisfies: Vec<String>,
    #[serde(default)]
    pub(crate) refines: Vec<String>,
    #[serde(default)]
    pub(crate) implements: Vec<String>,
    #[serde(default)]
    pub(crate) depends_on: Vec<String>,
    #[serde(default)]
    pub(crate) allocated_to: Vec<String>,
    #[serde(default)]
    pub(crate) mitigated_by: Vec<String>,
    #[serde(default)]
    pub(crate) relates_to: Vec<String>,
}

impl Links {
    /// Every (kind, target ids) pair, in the fixed order of [`Rel::ALL`].
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Rel, &[String])> {
        [
            (Rel::Verifies, self.verifies.as_slice()),
            (Rel::Satisfies, self.satisfies.as_slice()),
            (Rel::Refines, self.refines.as_slice()),
            (Rel::Implements, self.implements.as_slice()),
            (Rel::DependsOn, self.depends_on.as_slice()),
            (Rel::AllocatedTo, self.allocated_to.as_slice()),
            (Rel::MitigatedBy, self.mitigated_by.as_slice()),
            (Rel::RelatesTo, self.relates_to.as_slice()),
        ]
        .into_iter()
    }
}

/// An element being added: build with [`Draft::new`] and the setters, then
/// pass to [`LoadCx::add`].
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    /// The JSON Pointer of the node the element is made from. Its position is
    /// the element's `source`; `x-` keys removed from that mapping become the
    /// element's `extensions`.
    pub(crate) pointer: String,
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) title: Option<String>,
    pub(crate) variants: Option<Vec<String>>,
    /// Where `variants` is written; defaults to `<pointer>/variants`.
    pub(crate) variants_pointer: String,
    pub(crate) attrs: Value,
    /// (kind, target id, pointer of the target id in the file).
    pub(crate) links: Vec<(Rel, String, String)>,
}

impl Draft {
    pub(crate) fn new(
        pointer: impl Into<String>,
        id: impl Into<String>,
        kind: impl Into<String>,
    ) -> Draft {
        let pointer = pointer.into();
        let variants_pointer = format!("{pointer}/variants");
        Draft {
            pointer,
            id: id.into(),
            kind: kind.into(),
            title: None,
            variants: None,
            variants_pointer,
            attrs: Value::Object(Map::new()),
            links: Vec::new(),
        }
    }

    #[must_use]
    pub(crate) fn title(mut self, title: Option<String>) -> Draft {
        self.title = title;
        self
    }

    /// `attrs` must be a JSON object.
    #[must_use]
    pub(crate) fn attrs(mut self, attrs: Value) -> Draft {
        self.attrs = attrs;
        self
    }

    #[must_use]
    pub(crate) fn variants(mut self, variants: Option<Vec<String>>) -> Draft {
        self.variants = variants;
        self
    }

    /// `variants` written somewhere else than `<pointer>/variants` (for
    /// example `x-puzzle-variants`).
    #[must_use]
    pub(crate) fn variants_at(
        mut self,
        variants: Option<Vec<String>>,
        pointer: impl Into<String>,
    ) -> Draft {
        self.variants = variants;
        self.variants_pointer = pointer.into();
        self
    }

    /// One link; `pointer` is where its target id is written.
    #[must_use]
    pub(crate) fn link(
        mut self,
        rel: Rel,
        to: impl Into<String>,
        pointer: impl Into<String>,
    ) -> Draft {
        self.links.push((rel, to.into(), pointer.into()));
        self
    }

    /// The links of a `links:` mapping written at `<pointer>/links`.
    #[must_use]
    pub(crate) fn links(mut self, links: Option<&Links>) -> Draft {
        if let Some(links) = links {
            for (rel, targets) in links.iter() {
                for (index, to) in targets.iter().enumerate() {
                    let at = format!("{}/links/{}/{index}", self.pointer, rel.as_str());
                    self.links.push((rel, to.clone(), at));
                }
            }
        }
        self
    }
}

/// A handle on an element added by [`LoadCx::add`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ElemRef(pub(crate) usize);

/// Where the link targets and variants of each element are written, for the
/// graph checks. Parallel to `LoadCx::elements`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pending {
    pub(crate) link_pointers: Vec<String>,
    pub(crate) variants_pointer: String,
}

/// A loaded source file kept for checks that need the other files (records
/// validate their records against kinds defined in any records file).
#[derive(Debug, Clone)]
pub(crate) struct LoadedSource {
    pub(crate) rel: PathBuf,
    /// The file's document after `x-` keys were removed.
    pub(crate) value: Value,
}

/// What `Domain::load` adds to.
#[derive(Debug, Default)]
pub(crate) struct LoadCx {
    pub(crate) elements: Vec<Element>,
    pub(crate) meta: Vec<Meta>,
    pub(crate) pending: Vec<Pending>,
    pub(crate) diagnostics: Diagnostics,
    pub(crate) sources: Vec<LoadedSource>,
}

impl LoadCx {
    /// Adds an element made from `file`.
    pub(crate) fn add(&mut self, file: &SourceFile, draft: Draft) -> ElemRef {
        let index = self.elements.len();
        let extensions = file.ext(&draft.pointer).cloned().unwrap_or_default();
        let mut links = Vec::with_capacity(draft.links.len());
        let mut link_pointers = Vec::with_capacity(draft.links.len());
        for (rel, to, pointer) in draft.links {
            links.push(Link { rel, to });
            link_pointers.push(pointer);
        }
        self.elements.push(Element {
            id: draft.id,
            kind: draft.kind,
            title: draft.title,
            variants: draft.variants,
            source: file.origin(&draft.pointer),
            attrs: draft.attrs,
            links,
            extensions,
        });
        self.meta.push(Meta {
            file: file.index,
            pointer: draft.pointer,
        });
        self.pending.push(Pending {
            link_pointers,
            variants_pointer: draft.variants_pointer,
        });
        ElemRef(index)
    }

    /// Adds a link to an element already added; `pointer` is where the
    /// target id is written.
    #[allow(dead_code, reason = "extension point for the domain slices")]
    pub(crate) fn link(
        &mut self,
        element: ElemRef,
        rel: Rel,
        to: impl Into<String>,
        pointer: impl Into<String>,
    ) {
        self.elements[element.0]
            .links
            .push(Link { rel, to: to.into() });
        self.pending[element.0].link_pointers.push(pointer.into());
    }

    /// Sets one key of an element's `attrs`.
    #[allow(dead_code, reason = "extension point for the domain slices")]
    pub(crate) fn set_attr(&mut self, element: ElemRef, key: impl Into<String>, value: Value) {
        if let Value::Object(map) = &mut self.elements[element.0].attrs {
            map.insert(key.into(), value);
        }
    }

    #[allow(dead_code, reason = "extension point for the domain slices")]
    pub(crate) fn element(&self, element: ElemRef) -> &Element {
        &self.elements[element.0]
    }

    /// An error or warning at `pointer` of `file` (the code decides which).
    pub(crate) fn error(
        &mut self,
        file: &SourceFile,
        pointer: &str,
        code: &'static str,
        message: impl Into<String>,
    ) {
        self.diagnostics.push(file.diag(pointer, code, message));
    }

    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Gives every `x-` mapping of `file` that is not on an element's own node
    /// to the nearest element above it, under `<relative pointer>/<key>`
    /// (`storage/x-note`). Mappings with no element above are dropped.
    pub(crate) fn attach_extensions(&mut self, file: &SourceFile, first: usize) {
        let mut by_pointer: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, meta) in self.meta.iter().enumerate().skip(first) {
            by_pointer
                .entry(meta.pointer.as_str())
                .or_default()
                .push(index);
        }
        let mut pending: Vec<(&String, &Map<String, Value>)> = file
            .extensions
            .iter()
            .filter(|(pointer, _)| !by_pointer.contains_key(pointer.as_str()))
            .collect();
        pending.sort_by(|a, b| a.0.cmp(b.0));
        let mut updates: Vec<(usize, String, Value)> = Vec::new();
        for (pointer, map) in pending {
            let mut owner = pointer.as_str();
            let found = loop {
                match crate::yaml::parent(owner) {
                    Some(up) => {
                        owner = up;
                        if let Some(list) = by_pointer.get(owner) {
                            break Some(list);
                        }
                    }
                    None => break None,
                }
            };
            let Some(list) = found else { continue };
            let below = pointer[owner.len()..].trim_start_matches('/');
            for &index in list {
                for (key, value) in map {
                    updates.push((index, format!("{below}/{key}"), value.clone()));
                }
            }
        }
        for (index, key, value) in updates {
            self.elements[index].extensions.insert(key, value);
        }
    }
}

/// What `Domain::check` reads and adds to.
#[derive(Debug)]
pub(crate) struct CheckCx<'m> {
    model: &'m Model,
    pub(crate) diagnostics: Diagnostics,
    /// Errors appended only when the whole load has no other error.
    pub(crate) deferred: Diagnostics,
    /// (element index, key, value) to set in `attrs` after every check ran.
    pub(crate) attrs: Vec<(usize, String, Value)>,
    /// Document targets export must list, in first-use order.
    pub(crate) documents: Vec<String>,
    /// The loaded source files of this run.
    pub(crate) sources: Vec<LoadedSource>,
    /// (from element id, kind, target id) links to append after every check
    /// ran, followed by `Model::reindex`.
    pub(crate) links: Vec<(String, Rel, String)>,
    /// The keys of `links`, for deduplication.
    links_seen: HashSet<(String, Rel, String)>,
}

impl<'m> CheckCx<'m> {
    pub(crate) fn new(model: &'m Model) -> CheckCx<'m> {
        CheckCx {
            model,
            diagnostics: Diagnostics::new(),
            deferred: Diagnostics::new(),
            attrs: Vec::new(),
            documents: Vec::new(),
            sources: Vec::new(),
            links: Vec::new(),
            links_seen: HashSet::new(),
        }
    }

    /// The loaded source files of this run, in load order.
    pub(crate) fn sources(&self) -> &[LoadedSource] {
        &self.sources
    }

    /// Queues a link from `from_id` to `to`; applied after every check ran.
    /// Deduplicated against the element's existing links.
    pub(crate) fn add_link(&mut self, from_id: &str, rel: Rel, to: &str) {
        let Some(index) = self.model.index_of(from_id) else {
            return;
        };
        if self.model.elements[index]
            .links
            .iter()
            .any(|link| link.rel == rel && link.to == to)
        {
            return;
        }
        let key = (from_id.to_owned(), rel, to.to_owned());
        if self.links_seen.insert(key.clone()) {
            self.links.push(key);
        }
    }

    /// The span of `pointer` inside element `id` (`""` is the element; the
    /// pointer is relative to the element's node, so the YAML keys of its
    /// attrs work: `/scope/0/doc`).
    pub(crate) fn span(&self, id: &str, pointer: &str) -> Option<Span> {
        self.model
            .index_of(id)
            .map(|index| self.model.span_at(index, pointer))
    }

    /// The span of an absolute `pointer` of the file `rel` (workspace-relative).
    pub(crate) fn span_in_file(&self, rel: &std::path::Path, pointer: &str) -> Option<Span> {
        self.model
            .file_index(rel)
            .map(|file| self.model.span_in(file, pointer))
    }

    /// A diagnostic at `pointer` inside element `id`.
    pub(crate) fn diag(
        &self,
        id: &str,
        pointer: &str,
        code: &'static str,
        message: impl Into<String>,
    ) -> Diagnostic {
        let diagnostic = Diagnostic::new(code, message);
        match self.span(id, pointer) {
            Some(span) => diagnostic.with_span(span),
            None => diagnostic,
        }
    }

    /// Pushes a diagnostic at `pointer` inside element `id`.
    pub(crate) fn error(
        &mut self,
        id: &str,
        pointer: &str,
        code: &'static str,
        message: impl Into<String>,
    ) {
        let diagnostic = self.diag(id, pointer, code, message);
        self.diagnostics.push(diagnostic);
    }

    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Queues an error that is appended only if no error exists after every
    /// check and text hygiene (`E_MODEL_TEST_COVERAGE`).
    pub(crate) fn defer(&mut self, diagnostic: Diagnostic) {
        self.deferred.push(diagnostic);
    }

    /// Sets `attrs[key]` of element `id` once every check has run (a computed
    /// attribute such as `rpn` or `basis-resolved`).
    pub(crate) fn set_attr(&mut self, id: &str, key: impl Into<String>, value: Value) {
        if let Some(index) = self.model.index_of(id) {
            self.attrs.push((index, key.into(), value));
        }
    }

    /// Records that the model refers to document `target`; `export` lists it
    /// in `documents` with the headings `DocIndex` gives.
    pub(crate) fn use_document(&mut self, target: impl Into<String>) {
        let target = target.into();
        if !self.documents.contains(&target) {
            self.documents.push(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Ws;

    #[test]
    fn add_link_deduplicates_against_existing_and_queued_links() {
        let ws = Ws::new(&["requirements.yaml"]).file(
            "model/requirements.yaml",
            "format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-001
    text: A
    links:
      relates-to: [REQ-PWR-002]
  - id: REQ-PWR-002
    text: B
",
        );
        let model = ws.model();
        let mut cx = CheckCx::new(&model);
        cx.add_link("REQ-PWR-001", Rel::RelatesTo, "REQ-PWR-002");
        cx.add_link("REQ-PWR-001", Rel::Refines, "REQ-PWR-002");
        cx.add_link("REQ-PWR-001", Rel::Refines, "REQ-PWR-002");
        cx.add_link("REQ-PWR-002", Rel::RelatesTo, "REQ-PWR-001");
        assert_eq!(
            cx.links,
            [
                (
                    "REQ-PWR-001".to_owned(),
                    Rel::Refines,
                    "REQ-PWR-002".to_owned()
                ),
                (
                    "REQ-PWR-002".to_owned(),
                    Rel::RelatesTo,
                    "REQ-PWR-001".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn every_domain_has_a_distinct_name() {
        let mut names: Vec<_> = DOMAINS.iter().map(|d| d.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), DOMAINS.len());
    }

    #[test]
    fn formats_select_their_domain() {
        for (root, name) in [
            (
                serde_json::json!({"format": "puzzle-requirements/v1"}),
                "requirements",
            ),
            (serde_json::json!({"format": "puzzle-test/v1"}), "test"),
            (
                serde_json::json!({"format": "puzzle-records/v1"}),
                "records",
            ),
            (serde_json::json!({"openapi": "3.1.0"}), "protocol"),
            (serde_json::json!({"asyncapi": "3.0.0"}), "protocol"),
        ] {
            assert_eq!(detect(&root).map(super::Domain::name), Some(name), "{root}");
        }
        assert!(detect(&serde_json::json!({"format": "puzzle-requirements/v2"})).is_none());
        assert!(detect(&serde_json::json!({"openapi": "2.0"})).is_none());
    }
}
