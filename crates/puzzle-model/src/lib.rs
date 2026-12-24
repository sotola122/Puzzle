//! The design model: structured design data under `<workspace>/model/`
//! (requirements, tests, hardware, software, protocols, memory, parameters,
//! events, glossary, hazards, records, variants) loaded into one graph of
//! elements and links.
//!
//! [`load`] reads and validates the model; [`expand_view`] turns the body of a
//! ```` ```model ```` fence into Markdown; [`export`], [`show`] and [`schema`]
//! give tools and agents JSON.

mod docs;
mod domains;
mod export;
mod graph;
mod load;
mod model;
mod schema;
mod source;
mod text;
mod views;
mod yaml;

#[cfg(test)]
mod testing;

use std::path::{Path, PathBuf};

use puzzle_diag::Diagnostics;

pub use docs::{DocIndex, Outline, OutlineHeading};
pub use model::{Element, Link, Model, Origin, Rel};
pub use views::Expanded;

/// A model that loaded without errors, and its warnings.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub model: Model,
    /// Warnings (`W_MODEL_*`); never errors.
    pub diagnostics: Diagnostics,
}

/// Loads `<workspace_root>/model/index.yaml` and every file it names, and
/// runs every check. Without `model/index.yaml` the model is empty. `Err`
/// when any error was found; it carries the warnings too.
pub fn load(workspace_root: &Path, docs: &dyn DocIndex) -> Result<Loaded, Diagnostics> {
    load::run(workspace_root, docs, &[])
}

/// The Markdown of one `model` fence, and the elements its lines show. `body` is the fence content without the
/// opening and closing lines. Diagnostics have no span (the fence's opening
/// line) or a span whose `line` counts from the first body line (1) and whose
/// `file` is empty.
pub fn expand_view(model: &Model, body: &str) -> Result<Expanded, Diagnostics> {
    views::expand(model, body)
}

/// The model as `puzzle-model-export/v1` JSON.
pub fn export(model: &Model, docs: &dyn DocIndex, puzzle_version: &str) -> serde_json::Value {
    export::export(model, docs, puzzle_version)
}

/// The element `id` and the elements within `depth` links of it (both
/// directions), as `{"root": id, "elements": [...]}`; `None` when there is no
/// such element.
pub fn show(model: &Model, id: &str, depth: u32) -> Option<serde_json::Value> {
    export::show(model, id, depth)
}

/// What [`schema`] describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaKind {
    /// `model/index.yaml`.
    Model,
    Requirements,
    Test,
    Hardware,
    Software,
    Memory,
    Parameters,
    Events,
    Glossary,
    Hazards,
    Records,
    /// `x-puzzle-frame` in OpenAPI/AsyncAPI schemas.
    Frame,
    /// The body of a `model` fence.
    View,
    /// The output of [`export`].
    Export,
}

impl SchemaKind {
    pub const ALL: [SchemaKind; 14] = [
        SchemaKind::Model,
        SchemaKind::Requirements,
        SchemaKind::Test,
        SchemaKind::Hardware,
        SchemaKind::Software,
        SchemaKind::Memory,
        SchemaKind::Parameters,
        SchemaKind::Events,
        SchemaKind::Glossary,
        SchemaKind::Hazards,
        SchemaKind::Records,
        SchemaKind::Frame,
        SchemaKind::View,
        SchemaKind::Export,
    ];

    /// The name `puzzle model schema <kind>` takes.
    pub fn as_str(self) -> &'static str {
        match self {
            SchemaKind::Model => "model",
            SchemaKind::Requirements => "requirements",
            SchemaKind::Test => "test",
            SchemaKind::Hardware => "hardware",
            SchemaKind::Software => "software",
            SchemaKind::Memory => "memory",
            SchemaKind::Parameters => "parameters",
            SchemaKind::Events => "events",
            SchemaKind::Glossary => "glossary",
            SchemaKind::Hazards => "hazards",
            SchemaKind::Records => "records",
            SchemaKind::Frame => "frame",
            SchemaKind::View => "view",
            SchemaKind::Export => "export",
        }
    }

    pub fn from_name(name: &str) -> Option<SchemaKind> {
        SchemaKind::ALL
            .into_iter()
            .find(|kind| kind.as_str() == name)
    }
}

/// A JSON Schema (draft 2020-12).
pub fn schema(kind: SchemaKind) -> serde_json::Value {
    schema::schema(kind)
}

/// Gives every test item without an id the next free id of its area and
/// rewrites the files (`puzzle model ids`). `Err` means nothing was written
/// (a source file could not be read or parsed).
pub fn assign_test_ids(
    workspace_root: &Path,
    suite: Option<&str>,
) -> Result<IdsReport, Diagnostics> {
    domains::test::assign_ids(workspace_root, suite)
}

/// What [`assign_test_ids`] did: the ids it inserted and the diagnostics that
/// did not stop the other files from being written (`E_MODEL_TEST_ID_FLOW`).
#[derive(Debug, Clone)]
pub struct IdsReport {
    pub assigned: Vec<Assigned>,
    pub diagnostics: Diagnostics,
}

/// One id written by [`assign_test_ids`]: the file (relative to the workspace
/// root), the line of the inserted `id:` and the id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    pub file: PathBuf,
    pub line: u32,
    pub id: String,
}

/// The prh dictionary (YAML text) made from the glossary's `avoid` words;
/// `None` when the model has none.
pub fn glossary_prh(workspace_root: &Path) -> Result<Option<String>, Diagnostics> {
    domains::glossary::prh(workspace_root)
}
