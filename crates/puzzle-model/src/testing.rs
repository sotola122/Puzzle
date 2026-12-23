//! Helpers for the unit tests: a temporary workspace with a model, and a
//! `DocIndex` with fixed outlines.

use std::collections::HashMap;
use std::fs;

use puzzle_diag::Diagnostics;
use serde_json::Value;

use crate::docs::{DocIndex, Outline};
use crate::domains::Draft;
use crate::{Loaded, Model, Rel};

/// A temporary workspace whose `model/index.yaml` lists `sources`.
pub(crate) struct Ws {
    dir: tempfile::TempDir,
    sources: Vec<String>,
    variants: Vec<String>,
    extra: Vec<Draft>,
    docs: FakeDocs,
}

impl Ws {
    pub(crate) fn new(sources: &[&str]) -> Ws {
        Ws {
            dir: tempfile::tempdir().unwrap(),
            sources: sources.iter().map(|s| (*s).to_owned()).collect(),
            variants: Vec::new(),
            extra: Vec::new(),
            docs: FakeDocs::default(),
        }
    }

    /// Declares variants; each title is the id in upper case.
    pub(crate) fn variants(mut self, ids: &[&str]) -> Ws {
        self.variants = ids.iter().map(|s| (*s).to_owned()).collect();
        self
    }

    /// Writes a file, `name` relative to the workspace root.
    pub(crate) fn file(self, name: &str, body: &str) -> Ws {
        let path = self.dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
        self
    }

    /// Adds an element directly (for domains a test does not exercise).
    pub(crate) fn with_element(mut self, id: &str, kind: &str, links: &[(Rel, &str)]) -> Ws {
        let mut draft = Draft::new("", id, kind);
        for (rel, to) in links {
            draft = draft.link(*rel, *to, "");
        }
        self.extra.push(draft);
        self
    }

    /// Adds a `test.item` that verifies `requirements`.
    pub(crate) fn with_test_element(self, id: &str, requirements: &[&str]) -> Ws {
        let links: Vec<(Rel, &str)> = requirements.iter().map(|r| (Rel::Verifies, *r)).collect();
        self.with_element(id, "test.item", &links)
    }

    pub(crate) fn with_doc(mut self, target: &str, outline: Outline) -> Ws {
        self.docs.0.insert(target.to_owned(), outline);
        self
    }

    #[allow(dead_code, reason = "used by some test modules only")]
    pub(crate) fn root(&self) -> &std::path::Path {
        self.dir.path()
    }

    fn write_index(&self) {
        use std::fmt::Write as _;
        let mut index =
            String::from("format: puzzle-model/v1\nid: sensor-gateway\ntitle: Sensor Gateway\n");
        if !self.variants.is_empty() {
            index.push_str("variants:\n");
            for id in &self.variants {
                let _ = writeln!(index, "  - id: {id}\n    title: {}", id.to_uppercase());
            }
        }
        index.push_str("sources:\n");
        for source in &self.sources {
            let _ = writeln!(index, "  - {source}");
        }
        let path = self.dir.path().join("model/index.yaml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, index).unwrap();
    }

    pub(crate) fn load(&self) -> Result<Loaded, Diagnostics> {
        self.write_index();
        crate::load::run(self.dir.path(), &self.docs, &self.extra)
    }

    pub(crate) fn model(&self) -> Model {
        match self.load() {
            Ok(loaded) => loaded.model,
            Err(errors) => panic!("model does not load: {errors:?}"),
        }
    }

    pub(crate) fn docs(&self) -> &FakeDocs {
        &self.docs
    }
}

/// Documents with fixed outlines.
#[derive(Debug, Default)]
pub(crate) struct FakeDocs(pub(crate) HashMap<String, Outline>);

impl DocIndex for FakeDocs {
    fn outline(&self, target_id: &str) -> Option<Result<&Outline, Diagnostics>> {
        self.0.get(target_id).map(Ok)
    }
}

/// (code, line) of every diagnostic.
pub(crate) fn codes_and_lines(diagnostics: &Diagnostics) -> Vec<(&'static str, u32)> {
    diagnostics
        .iter()
        .map(|d| (d.code, d.span.as_ref().map_or(0, |s| s.line)))
        .collect()
}

/// Renders one `model` fence body against `model`.
pub(crate) fn view(model: &Model, body: &str) -> Result<String, Diagnostics> {
    crate::expand_view(model, body).map(|expanded| expanded.markdown)
}

/// The first diagnostic's code.
pub(crate) fn first_code(result: Result<impl Sized, Diagnostics>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(errors) => errors.iter().next().map_or("none", |d| d.code),
    }
}

#[allow(dead_code, reason = "used by some test modules only")]
pub(crate) fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}
