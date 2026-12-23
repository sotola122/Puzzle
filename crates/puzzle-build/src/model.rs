//! The design model in a build: the headings of the documents it refers to, and
//! the expansion of `model` fences.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use puzzle_config::Workspace;
use puzzle_diag::{Diagnostic, Diagnostics, Severity, codes, slash_path};
use puzzle_doc::{ElementLine, Expand, Expansion, Numbering, Source};

use crate::inputs;

/// The headings of the workspace's targets, as `puzzle-model` asks for them.
///
/// A target is read (assembled without expanding `model` fences, parsed) the first
/// time it is asked for, once, however many threads ask. The files read for each
/// target are kept for [`Docs::inputs`].
pub struct Docs {
    root: PathBuf,
    targets: Vec<TargetHeadings>,
    inputs: Mutex<Vec<PathBuf>>,
}

struct TargetHeadings {
    id: String,
    entry: PathBuf,
    root: PathBuf,
    numbering: Numbering,
    outline: OnceLock<Result<puzzle_model::Outline, Diagnostics>>,
}

impl fmt::Debug for Docs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Docs").finish_non_exhaustive()
    }
}

impl Docs {
    pub fn new(workspace: &Workspace) -> Self {
        Self {
            root: workspace.root.clone(),
            targets: workspace
                .targets
                .iter()
                .map(|target| TargetHeadings {
                    id: target.id.clone(),
                    entry: target.entry.clone(),
                    root: target.root.clone(),
                    numbering: inputs::numbering(&target.profile),
                    outline: OnceLock::new(),
                })
                .collect(),
            inputs: Mutex::new(Vec::new()),
        }
    }

    fn read(&self, target: &TargetHeadings) -> Result<puzzle_model::Outline, Diagnostics> {
        let source = Source {
            entry: &target.entry,
            target_root: &target.root,
            workspace_root: &self.root,
            expand: None,
        };
        let assembled = puzzle_doc::assemble_text(&source)?;
        self.remember_inputs(&assembled.inputs);
        let document = puzzle_doc::parse(&assembled)?;
        let outline = document.outline(&target.numbering);
        Ok(puzzle_model::Outline {
            title: outline.title,
            headings: outline
                .headings
                .into_iter()
                .map(|h| puzzle_model::OutlineHeading {
                    level: h.level,
                    number: h.number,
                    text: h.text,
                    parent: h.parent,
                    span: h.span,
                })
                .collect(),
        })
    }

    fn remember_inputs(&self, paths: &[PathBuf]) {
        let Ok(mut inputs) = self.inputs.lock() else {
            return;
        };
        for path in paths {
            if !inputs.contains(path) {
                inputs.push(path.clone());
            }
        }
    }

    /// The files read to build the outlines of the targets asked for so far.
    pub fn inputs(&self) -> Vec<PathBuf> {
        match self.inputs.lock() {
            Ok(inputs) => inputs.clone(),
            Err(_) => Vec::new(),
        }
    }
}

impl puzzle_model::DocIndex for Docs {
    fn outline(&self, target_id: &str) -> Option<Result<&puzzle_model::Outline, Diagnostics>> {
        let target = self.targets.iter().find(|target| target.id == target_id)?;
        let outline = target.outline.get_or_init(|| self.read(target));
        Some(outline.as_ref().map_err(Clone::clone))
    }
}

/// Loads and checks the workspace's design model.
pub fn load(workspace: &Workspace) -> Result<puzzle_model::Loaded, Diagnostics> {
    load_with(workspace, &Docs::new(workspace))
}

/// Loads and checks the workspace's design model, reading target headings through
/// `docs`, which keeps the files it read as inputs of the targets.
pub fn load_with(workspace: &Workspace, docs: &Docs) -> Result<puzzle_model::Loaded, Diagnostics> {
    puzzle_model::load(&workspace.root, docs)
}

/// Expands the `model` fences of every target from one model, loaded the first time a
/// fence is met.
pub(crate) struct ModelExpander<'a> {
    pub workspace: &'a Workspace,
    pub docs: &'a Docs,
    pub model: &'a OnceLock<Result<puzzle_model::Loaded, Diagnostics>>,
    /// Whether a failed load was already reported in full; the next fence reports it
    /// in one line.
    pub reported: &'a AtomicBool,
}

impl fmt::Debug for ModelExpander<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelExpander").finish_non_exhaustive()
    }
}

impl ModelExpander<'_> {
    fn model_index(&self) -> PathBuf {
        self.workspace.root.join("model").join("index.yaml")
    }

    /// A failed load is reported in full once per build; every later fence gets one
    /// short diagnostic with the code of the first load error.
    fn load_failure(&self, diagnostics: &Diagnostics) -> Diagnostics {
        if !self.reported.swap(true, Ordering::AcqRel) {
            return load_errors(diagnostics);
        }
        let code = diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
            .or_else(|| diagnostics.iter().next())
            .map_or(codes::E_MODEL_PARSE, |d| d.code);
        Diagnostics::from(Diagnostic::new(
            code,
            "the model failed to load; run `puzzle model check`",
        ))
    }
}

impl Expand for ModelExpander<'_> {
    fn expand(&self, body: &str) -> Result<Expansion, Diagnostics> {
        let loaded = match self
            .model
            .get_or_init(|| load_with(self.workspace, self.docs))
        {
            Ok(loaded) => loaded,
            Err(diagnostics) => return Err(self.load_failure(diagnostics)),
        };
        let expanded = puzzle_model::expand_view(&loaded.model, body)?;
        let elements = expanded
            .elements
            .into_iter()
            .filter_map(|(line, id)| {
                let origin = &loaded.model.element(&id)?.source;
                let source = format!("{}:{}", slash_path(&origin.file), origin.line);
                Some(ElementLine { line, id, source })
            })
            .collect();

        let mut inputs = Vec::new();
        push_unique(&mut inputs, self.model_index());
        for file in loaded.model.files() {
            push_unique(&mut inputs, self.workspace.root.join(file));
        }
        Ok(Expansion {
            markdown: expanded.markdown,
            inputs,
            elements,
        })
    }

    fn inputs(&self) -> Vec<PathBuf> {
        let mut inputs = Vec::new();
        match self.model.get() {
            Some(Ok(loaded)) => {
                push_unique(&mut inputs, self.model_index());
                for file in loaded.model.files() {
                    push_unique(&mut inputs, self.workspace.root.join(file));
                }
            }
            Some(Err(_)) => {
                push_unique(&mut inputs, self.model_index());
                // A failed load keeps no model to list its sources from: every
                // YAML or JSON file under `model/` is an input.
                let mut found = Vec::new();
                collect_model_files(&self.workspace.root.join("model"), &mut found);
                found.sort();
                for file in found {
                    push_unique(&mut inputs, file);
                }
            }
            None => {}
        }
        for input in self.docs.inputs() {
            push_unique(&mut inputs, input);
        }
        inputs
    }
}

fn push_unique(inputs: &mut Vec<PathBuf>, path: PathBuf) {
    if !inputs.contains(&path) {
        inputs.push(path);
    }
}

fn collect_model_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_model_files(&path, out);
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("yaml" | "yml" | "json")
        ) {
            out.push(path);
        }
    }
}

/// The errors of a failed model load, for a fence. The assembler puts every position of
/// an expansion in the Markdown file, so a position in a model file goes into the
/// message instead. Warnings are not reported by a build.
fn load_errors(diagnostics: &Diagnostics) -> Diagnostics {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .cloned()
        .map(|mut d| {
            if let Some(span) = d.span.take() {
                d.message = format!(
                    "{}:{}:{}: {}",
                    slash_path(&span.file),
                    span.line,
                    span.column,
                    d.message
                );
            }
            d
        })
        .collect()
}
