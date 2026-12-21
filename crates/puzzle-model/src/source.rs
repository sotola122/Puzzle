//! `model/index.yaml`, the source globs and the files they name.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use globset::GlobBuilder;
use puzzle_diag::{Diagnostic, Diagnostics, Span, codes, slash_path};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::model::Origin;
use crate::yaml::{self, Positions};

/// The model's entry point, relative to the workspace root.
pub(crate) const INDEX: &str = "model/index.yaml";
pub(crate) const INDEX_FORMAT: &str = "puzzle-model/v1";

/// `model/index.yaml`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[schemars(title = "Puzzle model index (model/index.yaml)")]
pub(crate) struct IndexFile {
    /// `puzzle-model/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    pub(crate) format: String,
    /// The model's id.
    pub(crate) id: String,
    /// The model's title.
    pub(crate) title: String,
    /// The variants (product variations) elements may be restricted to.
    #[serde(default)]
    pub(crate) variants: Vec<VariantDef>,
    /// Globs of the source files, relative to the directory of `index.yaml`.
    /// `../` is allowed. Processed in order; the matches of one glob are
    /// sorted by path; a file matched twice is read once.
    #[schemars(length(min = 1))]
    pub(crate) sources: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct VariantDef {
    pub(crate) id: String,
    /// Shown in tables; the id when omitted.
    #[serde(default)]
    pub(crate) title: Option<String>,
}

/// One parsed file of the model.
#[derive(Debug, Clone)]
pub(crate) struct SourceFile {
    /// Index of the file in `Model::files` (`index.yaml` is 0).
    pub(crate) index: usize,
    /// Absolute path.
    pub(crate) path: PathBuf,
    /// Path relative to the workspace root; what diagnostics and `Origin` show.
    pub(crate) rel: PathBuf,
    /// The document, with the `x-` keys removed once `strip_extensions` ran.
    pub(crate) value: Value,
    pub(crate) positions: Positions,
    /// The removed `x-` keys, by the pointer of the mapping that held them.
    pub(crate) extensions: HashMap<String, Map<String, Value>>,
}

impl SourceFile {
    /// Reads and parses one file. `E_IO` when it cannot be read,
    /// `E_MODEL_PARSE` on a syntax error.
    pub(crate) fn read(root: &Path, path: &Path, index: usize) -> Result<SourceFile, Diagnostics> {
        let rel = relative(root, path);
        let text = std::fs::read_to_string(path).map_err(|error| {
            Diagnostic::new(
                codes::E_IO,
                format!("cannot read {}: {error}", slash_path(&rel)),
            )
            .with_span(Span {
                file: rel.clone(),
                line: 1,
                column: 1,
            })
        })?;
        Self::from_text(rel, path.to_path_buf(), &text, index)
    }

    pub(crate) fn from_text(
        rel: PathBuf,
        path: PathBuf,
        text: &str,
        index: usize,
    ) -> Result<SourceFile, Diagnostics> {
        let parsed = yaml::parse(text).map_err(|error| {
            let pos = error.pos.unwrap_or(yaml::Pos::START);
            Diagnostics::from(
                Diagnostic::new(codes::E_MODEL_PARSE, error.message).with_span(Span {
                    file: rel.clone(),
                    line: pos.line,
                    column: pos.column,
                }),
            )
        })?;
        Ok(SourceFile {
            index,
            path,
            rel,
            value: parsed.value,
            positions: parsed.positions,
            extensions: HashMap::new(),
        })
    }

    /// Removes the `x-` keys into `extensions`.
    pub(crate) fn strip_extensions(&mut self) {
        self.extensions = yaml::strip_extensions(&mut self.value);
    }

    /// The span of the node at `pointer` (or its nearest positioned ancestor).
    pub(crate) fn span(&self, pointer: &str) -> Span {
        let pos = self.positions.nearest(pointer);
        Span {
            file: self.rel.clone(),
            line: pos.line,
            column: pos.column,
        }
    }

    pub(crate) fn origin(&self, pointer: &str) -> Origin {
        Origin {
            file: self.rel.clone(),
            line: self.positions.nearest(pointer).line,
        }
    }

    /// A diagnostic placed at `pointer`.
    pub(crate) fn diag(
        &self,
        pointer: &str,
        code: &'static str,
        message: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic::new(code, message).with_span(self.span(pointer))
    }

    /// The value at `pointer` (`x-` keys removed).
    pub(crate) fn get(&self, pointer: &str) -> Option<&Value> {
        self.value.pointer(pointer)
    }

    /// The `x-` keys removed from the mapping at `pointer`.
    pub(crate) fn ext(&self, pointer: &str) -> Option<&Map<String, Value>> {
        self.extensions.get(pointer)
    }

    /// The keys of the mapping at `pointer` in written order (`x-` keys
    /// included).
    pub(crate) fn keys_in_order(&self, pointer: &str) -> &[String] {
        self.positions.keys_in_order(pointer)
    }

    /// The mapping at `pointer` without the keys in `exclude`, as a JSON
    /// object: the `attrs` of an element made from that node.
    pub(crate) fn attrs(&self, pointer: &str, exclude: &[&str]) -> Value {
        let mut out = Map::new();
        if let Some(Value::Object(map)) = self.get(pointer) {
            for (key, value) in map {
                if !exclude.contains(&key.as_str()) {
                    out.insert(key.clone(), value.clone());
                }
            }
        }
        Value::Object(out)
    }

    /// The whole document as `T`. The schema check has already run, so an
    /// error here is a mismatch between a domain's schema and its types; it is
    /// reported as `E_MODEL_SCHEMA`.
    pub(crate) fn parse<T: DeserializeOwned>(&self) -> Result<T, Diagnostic> {
        self.parse_at("")
    }

    /// The node at `pointer` as `T`.
    pub(crate) fn parse_at<T: DeserializeOwned>(&self, pointer: &str) -> Result<T, Diagnostic> {
        let value = self.get(pointer).unwrap_or(&Value::Null);
        T::deserialize(value)
            .map_err(|error| self.diag(pointer, codes::E_MODEL_SCHEMA, error.to_string()))
    }
}

/// The index file and the source paths it names.
#[derive(Debug, Clone)]
pub(crate) struct Opened {
    pub(crate) index: SourceFile,
    pub(crate) def: IndexFile,
    /// Absolute paths of the sources, in load order, without duplicates.
    pub(crate) sources: Vec<PathBuf>,
    /// Problems with the index itself (unmatched globs, ...); loading goes on.
    pub(crate) diagnostics: Diagnostics,
    /// Text hygiene results for `index.yaml`, reported after everything else.
    pub(crate) hygiene: Diagnostics,
}

/// Reads `model/index.yaml` and resolves its globs. `Ok(None)` when the file
/// does not exist (the workspace has no model). A syntax or schema error of
/// the index is `Err`; unmatched globs are in `Opened::diagnostics`.
pub(crate) fn open(root: &Path) -> Result<Option<Opened>, Diagnostics> {
    let path = root.join(INDEX);
    if !path.is_file() {
        return Ok(None);
    }
    let mut index = SourceFile::read(root, &path, 0)?;
    let mut hygiene = Diagnostics::new();
    crate::text::check(&index.value, &index.positions, &index.rel, &mut hygiene);
    index.strip_extensions();
    let validator = yaml::validator(&crate::schema::index_schema());
    let violations = yaml::violations(&validator, &index.value, &index.positions);
    if !violations.is_empty() {
        return Err(violations
            .into_iter()
            .map(|v| {
                Diagnostic::new(codes::E_MODEL_SCHEMA, v.message).with_span(Span {
                    file: index.rel.clone(),
                    line: v.pos.line,
                    column: v.pos.column,
                })
            })
            .collect());
    }
    let def: IndexFile = index.parse().map_err(Diagnostics::from)?;
    let mut diagnostics = Diagnostics::new();
    let mut seen_variants = HashSet::new();
    for (i, variant) in def.variants.iter().enumerate() {
        if !seen_variants.insert(variant.id.as_str()) {
            diagnostics.push(index.diag(
                &format!("/variants/{i}/id"),
                codes::E_MODEL_ID_DUPLICATE,
                format!("variant `{}` is declared twice", variant.id),
            ));
        }
    }
    let model_dir = path.parent().unwrap_or(root).to_path_buf();
    let mut seen: HashSet<PathBuf> = HashSet::from([normalize(&path)]);
    let mut sources = Vec::new();
    for (i, pattern) in def.sources.iter().enumerate() {
        let pointer = format!("/sources/{i}");
        match expand_glob(&model_dir, pattern) {
            Ok(Matched::Files(found)) if !found.is_empty() => {
                for file in found {
                    if seen.insert(file.clone()) {
                        sources.push(file);
                    }
                }
            }
            Ok(Matched::Files(_)) => diagnostics.push(index.diag(
                &pointer,
                codes::E_MODEL_SOURCE_NOT_FOUND,
                format!("source `{pattern}` matches no file"),
            )),
            Ok(Matched::BadExtension(file)) => diagnostics.push(index.diag(
                &pointer,
                codes::E_MODEL_FORMAT,
                format!(
                    "source `{}` is not a .yaml, .yml or .json file",
                    slash_path(&relative(root, &file))
                ),
            )),
            Err(message) => diagnostics.push(index.diag(&pointer, codes::E_MODEL_SCHEMA, message)),
        }
    }
    Ok(Some(Opened {
        index,
        def,
        sources,
        diagnostics,
        hygiene,
    }))
}

enum Matched {
    Files(Vec<PathBuf>),
    /// A literal path that exists but is not YAML or JSON.
    BadExtension(PathBuf),
}

fn has_meta(text: &str) -> bool {
    text.contains(['*', '?', '[', '{'])
}

fn is_model_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("yaml" | "yml" | "json")
    )
}

/// The files `pattern` names, relative to `dir`, sorted by path.
fn expand_glob(dir: &Path, pattern: &str) -> Result<Matched, String> {
    if !has_meta(pattern) {
        let joined = normalize(&dir.join(pattern));
        if !joined.is_file() {
            return Ok(Matched::Files(Vec::new()));
        }
        if !is_model_file(&joined) {
            return Ok(Matched::BadExtension(joined));
        }
        return Ok(Matched::Files(vec![joined]));
    }
    // Split the pattern (never the workspace path) into the literal leading
    // components and the glob rest; join the literal part onto `dir` as a
    // plain path so that a workspace directory with glob characters still
    // works.
    let mut literal = PathBuf::new();
    let mut rest: Vec<String> = Vec::new();
    for component in Path::new(pattern).components() {
        let text = component.as_os_str().to_string_lossy();
        if rest.is_empty() && !has_meta(&text) {
            literal.push(component);
        } else {
            rest.push(text.into_owned());
        }
    }
    let base = normalize(&dir.join(&literal));
    let glob = GlobBuilder::new(&rest.join("/"))
        .literal_separator(true)
        .build()
        .map_err(|error| format!("source `{pattern}` is not a valid glob: {error}"))?
        .compile_matcher();
    let mut found: Vec<PathBuf> = walkdir::WalkDir::new(&base)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if entry.path() == base.as_path() || !entry.file_type().is_dir() {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            !(name.starts_with('.') || name == "target" || name == "node_modules")
        })
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file() || entry.path().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|path| {
            path.strip_prefix(&base)
                .is_ok_and(|below| glob.is_match(slash_path(below)))
        })
        .filter(|path| is_model_file(path))
        .collect();
    found.sort_by_key(|path| slash_path(path));
    Ok(Matched::Files(found))
}

/// `path` with `.` and `..` resolved lexically.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(component);
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` relative to the workspace root, with `..` components when it lies
/// outside; never absolute.
pub(crate) fn relative(root: &Path, path: &Path) -> PathBuf {
    let root = normalize(root);
    let path = normalize(path);
    if let Ok(rel) = path.strip_prefix(&root) {
        return rel.to_path_buf();
    }
    let root_parts: Vec<_> = root.components().collect();
    let path_parts: Vec<_> = path.components().collect();
    let common = root_parts
        .iter()
        .zip(&path_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = PathBuf::new();
    for _ in common..root_parts.len() {
        out.push("..");
    }
    for part in &path_parts[common..] {
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn workspace(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, body) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        }
        dir
    }

    const INDEX_HEAD: &str = "format: puzzle-model/v1\nid: sensor-gateway\ntitle: Sensor Gateway\n";

    #[test]
    fn no_index_is_no_model() {
        let dir = workspace(&[]);
        assert!(open(dir.path()).unwrap().is_none());
    }

    #[test]
    fn globs_are_sorted_within_and_ordered_across_patterns_without_duplicates() {
        let index = format!(
            "{INDEX_HEAD}sources:\n  - hw/*.yaml\n  - req.yaml\n  - hw/a.yaml\n  - ../shared/*.yml\n"
        );
        let dir = workspace(&[
            ("model/index.yaml", &index),
            ("model/hw/b.yaml", ""),
            ("model/hw/a.yaml", ""),
            ("model/hw/notes.txt", ""),
            ("model/req.yaml", ""),
            ("shared/x.yml", ""),
        ]);
        let opened = open(dir.path()).unwrap().unwrap();
        assert!(opened.diagnostics.is_empty());
        let rel: Vec<String> = opened
            .sources
            .iter()
            .map(|p| slash_path(&relative(dir.path(), p)))
            .collect();
        assert_eq!(
            rel,
            [
                "model/hw/a.yaml",
                "model/hw/b.yaml",
                "model/req.yaml",
                "shared/x.yml"
            ]
        );
    }

    #[test]
    fn unmatched_glob_is_reported_on_its_line() {
        let index = format!("{INDEX_HEAD}sources:\n  - req.yaml\n  - missing/*.yaml\n");
        let dir = workspace(&[("model/index.yaml", &index), ("model/req.yaml", "")]);
        let opened = open(dir.path()).unwrap().unwrap();
        let found: Vec<_> = opened
            .diagnostics
            .iter()
            .map(|d| (d.code, d.span.as_ref().unwrap().line))
            .collect();
        assert_eq!(found, [(codes::E_MODEL_SOURCE_NOT_FOUND, 6)]);
    }

    #[test]
    fn index_schema_violation_names_the_instance_path() {
        let dir = workspace(&[(
            "model/index.yaml",
            "format: puzzle-model/v1\nid: sensor-gateway\nsources: [a.yaml]\nextra: 1\n",
        )]);
        let errors = open(dir.path()).unwrap_err();
        assert!(errors.iter().all(|d| d.code == codes::E_MODEL_SCHEMA));
        assert!(errors.iter().any(|d| d.message.contains("title")));
        assert!(errors.iter().any(|d| d.span.as_ref().unwrap().line == 4));
    }

    #[test]
    fn index_syntax_error_has_a_line() {
        let dir = workspace(&[("model/index.yaml", "format: [\n")]);
        let errors = open(dir.path()).unwrap_err();
        assert_eq!(errors.iter().next().unwrap().code, codes::E_MODEL_PARSE);
    }

    #[test]
    fn normalize_resolves_dot_segments() {
        assert_eq!(
            normalize(Path::new("/w/model/../shared/./a.yml")),
            PathBuf::from("/w/shared/a.yml")
        );
    }

    #[test]
    fn relative_of_a_path_outside_the_workspace_uses_parent_segments() {
        assert_eq!(
            relative(Path::new("/w/workspace"), Path::new("/w/shared/x.yml")),
            PathBuf::from("../shared/x.yml")
        );
        assert_eq!(
            relative(
                Path::new("/w/workspace"),
                Path::new("/w/shared/../other/x.yml")
            ),
            PathBuf::from("../other/x.yml")
        );
    }

    #[test]
    fn globs_work_when_the_workspace_path_has_glob_characters() {
        let dir = workspace(&[]);
        // `*` and `?` are not allowed in Windows file names.
        let name = if cfg!(windows) {
            "ws[1]{x}"
        } else {
            "ws[1]{x}*?"
        };
        let root = dir.path().join(name);
        fs::create_dir_all(root.join("model/hw")).unwrap();
        fs::write(
            root.join("model/index.yaml"),
            format!("{INDEX_HEAD}sources:\n  - hw/*.yaml\n"),
        )
        .unwrap();
        fs::write(root.join("model/hw/a.yaml"), "").unwrap();
        fs::write(root.join("model/hw/b.yaml"), "").unwrap();
        let opened = open(&root).unwrap().unwrap();
        assert!(opened.diagnostics.is_empty());
        let rel: Vec<String> = opened
            .sources
            .iter()
            .map(|p| slash_path(&relative(&root, p)))
            .collect();
        assert_eq!(rel, ["model/hw/a.yaml", "model/hw/b.yaml"]);
    }

    #[test]
    fn glob_walk_skips_hidden_and_build_directories_and_symlinked_dirs() {
        let dir = workspace(&[]);
        let root = dir.path();
        for (path, body) in [
            (
                "model/index.yaml",
                format!("{INDEX_HEAD}sources:\n  - \"*.yaml\"\n  - \"*/*.yaml\"\n"),
            ),
            ("model/a.yaml", String::new()),
            ("model/sub/ok.yaml", String::new()),
            ("model/.hidden/b.yaml", String::new()),
            ("model/target/c.yaml", String::new()),
            ("model/node_modules/d.yaml", String::new()),
        ] {
            let full = root.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, body).unwrap();
        }
        #[cfg(unix)]
        {
            let outside = dir.path().join("outside");
            fs::create_dir_all(&outside).unwrap();
            fs::write(outside.join("e.yaml"), "").unwrap();
            std::os::unix::fs::symlink(&outside, root.join("model/linked")).unwrap();
        }
        let opened = open(root).unwrap().unwrap();
        assert!(opened.diagnostics.is_empty());
        let rel: Vec<String> = opened
            .sources
            .iter()
            .map(|p| slash_path(&relative(root, p)))
            .collect();
        assert_eq!(rel, ["model/a.yaml", "model/sub/ok.yaml"]);
    }

    #[test]
    fn globs_can_name_a_directory_the_walk_skips_by_default() {
        let index = format!("{INDEX_HEAD}sources:\n  - target/*.yaml\n");
        let dir = workspace(&[("model/index.yaml", &index), ("model/target/a.yaml", "")]);
        let opened = open(dir.path()).unwrap().unwrap();
        assert!(opened.diagnostics.is_empty());
        let rel: Vec<String> = opened
            .sources
            .iter()
            .map(|p| slash_path(&relative(dir.path(), p)))
            .collect();
        assert_eq!(rel, ["model/target/a.yaml"]);
    }
}
