//! The loaded model: elements, their links and the indexes over them.

use std::collections::HashMap;
use std::path::PathBuf;

use indexmap::IndexSet;
use puzzle_diag::Span;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::yaml::Positions;

/// Where an element is written: the file relative to the workspace root and
/// the 1-based line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Origin {
    pub file: PathBuf,
    pub line: u32,
}

/// The kind of a link. The set is fixed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Rel {
    Verifies,
    Satisfies,
    Refines,
    Implements,
    DependsOn,
    AllocatedTo,
    MitigatedBy,
    RelatesTo,
}

impl Rel {
    pub const ALL: [Rel; 8] = [
        Rel::Verifies,
        Rel::Satisfies,
        Rel::Refines,
        Rel::Implements,
        Rel::DependsOn,
        Rel::AllocatedTo,
        Rel::MitigatedBy,
        Rel::RelatesTo,
    ];

    /// The name as written in YAML and JSON (`depends-on`).
    pub fn as_str(self) -> &'static str {
        match self {
            Rel::Verifies => "verifies",
            Rel::Satisfies => "satisfies",
            Rel::Refines => "refines",
            Rel::Implements => "implements",
            Rel::DependsOn => "depends-on",
            Rel::AllocatedTo => "allocated-to",
            Rel::MitigatedBy => "mitigated-by",
            Rel::RelatesTo => "relates-to",
        }
    }

    pub fn from_name(name: &str) -> Option<Rel> {
        Rel::ALL.into_iter().find(|rel| rel.as_str() == name)
    }
}

/// A link from the element that holds it to the element `to`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Link {
    pub rel: Rel,
    pub to: String,
}

/// One element of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: String,
    /// `<domain>.<type>`, for example `hardware.net`.
    pub kind: String,
    pub title: Option<String>,
    /// The variant ids the element applies to; `None` is every variant.
    pub variants: Option<Vec<String>>,
    pub source: Origin,
    /// The fields of the element under their YAML key names (a JSON object).
    pub attrs: Value,
    pub links: Vec<Link>,
    /// The `x-` keys of the element.
    pub extensions: Map<String, Value>,
}

/// A variant declared in `model/index.yaml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variant {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// A loaded file: its path relative to the workspace and the positions of its
/// nodes, kept so that checks and views can place diagnostics after loading.
#[derive(Debug, Clone)]
pub(crate) struct FileInfo {
    pub(crate) rel: PathBuf,
    pub(crate) positions: Positions,
}

/// Where an element came from: the file (index into `Model::sources`) and the
/// JSON Pointer of the node it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Meta {
    pub(crate) file: usize,
    pub(crate) pointer: String,
}

/// The design model of a workspace.
#[derive(Debug, Clone, Default)]
pub struct Model {
    /// `model/index.yaml` exists.
    pub(crate) present: bool,
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) variants: Vec<Variant>,
    pub(crate) elements: Vec<Element>,
    /// Parallel to `elements`.
    pub(crate) meta: Vec<Meta>,
    pub(crate) by_id: HashMap<String, usize>,
    /// Parallel to `elements`: the links that point at each element, as
    /// (kind, index of the element that holds the link).
    pub(crate) incoming: Vec<Vec<(Rel, usize)>>,
    /// Absolute paths: `model/index.yaml` first, then the sources in load order.
    pub(crate) files: Vec<PathBuf>,
    /// Parallel to `files`.
    pub(crate) sources: Vec<FileInfo>,
    /// Document targets the checks referred to; `export` lists exactly these.
    pub(crate) documents: IndexSet<String>,
}

impl Model {
    /// Every element in load order: files in index order, then file order.
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    pub fn element(&self, id: &str) -> Option<&Element> {
        self.by_id.get(id).map(|&index| &self.elements[index])
    }

    /// `model/index.yaml` and every source file, as absolute paths, in load
    /// order. Empty when the workspace has no model.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub(crate) fn index_of(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    /// The elements of one kind, in load order.
    pub(crate) fn of_kind<'a>(&'a self, kind: &str) -> impl Iterator<Item = &'a Element> {
        self.elements
            .iter()
            .filter(move |element| element.kind == kind)
    }

    /// The links that point at `id`: (kind, element that holds the link).
    pub(crate) fn incoming<'a>(
        &'a self,
        id: &str,
    ) -> impl Iterator<Item = (Rel, &'a Element)> + 'a {
        let list = self
            .index_of(id)
            .map_or(&[][..], |index| self.incoming[index].as_slice());
        list.iter().map(|&(rel, from)| (rel, &self.elements[from]))
    }

    pub(crate) fn variants(&self) -> &[Variant] {
        &self.variants
    }

    pub(crate) fn variant(&self, id: &str) -> Option<&Variant> {
        self.variants.iter().find(|variant| variant.id == id)
    }

    /// The span of the node at `pointer` inside the element `index` (`""` is
    /// the element itself; the pointer is relative to the element's node).
    pub(crate) fn span_at(&self, index: usize, pointer: &str) -> Span {
        let meta = &self.meta[index];
        let mut full = String::with_capacity(meta.pointer.len() + pointer.len());
        full.push_str(&meta.pointer);
        full.push_str(pointer);
        self.span_in(meta.file, &full)
    }

    /// The span of the node at an absolute `pointer` of file `file`.
    pub(crate) fn span_in(&self, file: usize, pointer: &str) -> Span {
        let info = &self.sources[file];
        let pos = info.positions.nearest(pointer);
        Span {
            file: info.rel.clone(),
            line: pos.line,
            column: pos.column,
        }
    }

    /// The index of the loaded file whose workspace-relative path is `rel`.
    pub(crate) fn file_index(&self, rel: &std::path::Path) -> Option<usize> {
        self.sources.iter().position(|info| info.rel == rel)
    }

    /// Rebuilds `by_id` (first definition wins) and `incoming` (links to
    /// unknown ids are skipped).
    pub(crate) fn reindex(&mut self) {
        self.by_id.clear();
        for (index, element) in self.elements.iter().enumerate() {
            self.by_id.entry(element.id.clone()).or_insert(index);
        }
        self.incoming = vec![Vec::new(); self.elements.len()];
        for (from, element) in self.elements.iter().enumerate() {
            for link in &element.links {
                if let Some(&to) = self.by_id.get(&link.to) {
                    self.incoming[to].push((link.rel, from));
                }
            }
        }
    }
}
