//! `puzzle-glossary/v1` (spec section 12): fixed terms and their aliases,
//! plus the prh dictionary made from their `avoid` words (section 14).

use std::collections::HashMap;
use std::path::Path;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::Model;
use crate::source::{self, SourceFile};
use crate::yaml;

pub(crate) const FORMAT: &str = "puzzle-glossary/v1";
pub(crate) const KIND: &str = "glossary.term";
const TITLE: &str = "Puzzle glossary (puzzle-glossary/v1)";

/// A `puzzle-glossary/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct GlossaryFile {
    /// `puzzle-glossary/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    terms: Vec<Term>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs after loading; the struct defines the schema"
)]
struct Term {
    id: String,
    #[serde(rename = "term")]
    name: String,
    #[serde(default)]
    reading: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    avoid: Vec<String>,
    #[serde(default)]
    definition: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Glossary;

impl Domain for Glossary {
    fn name(&self) -> &'static str {
        "glossary"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<GlossaryFile>(FORMAT, TITLE)
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: GlossaryFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, term) in doc.terms.iter().enumerate() {
            let pointer = format!("/terms/{index}");
            cx.add(
                file,
                Draft::new(&pointer, &term.id, KIND)
                    .title(Some(term.name.clone()))
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(term.variants.clone())
                    .links(term.links.as_ref()),
            );
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        let mut seen: HashMap<String, String> = HashMap::new();
        for term in model.of_kind(KIND) {
            if let Some(name) = term.attrs.get("term").and_then(Value::as_str)
                && let Some(first) = record_name(&mut seen, name, &term.id)
            {
                cx.error(
                    &term.id,
                    "/term",
                    codes::E_MODEL_GLOSSARY_DUPLICATE,
                    format!("term `{name}` is already used by `{first}`"),
                );
            }
            if let Some(Value::Array(aliases)) = term.attrs.get("aliases") {
                for (index, alias) in aliases.iter().enumerate() {
                    let Some(alias) = alias.as_str() else {
                        continue;
                    };
                    if let Some(first) = record_name(&mut seen, alias, &term.id) {
                        cx.error(
                            &term.id,
                            &format!("/aliases/{index}"),
                            codes::E_MODEL_GLOSSARY_DUPLICATE,
                            format!("alias `{alias}` is already used by `{first}`"),
                        );
                    }
                }
            }
        }
    }
}

/// Remembers `name` for element `id`, returning the first element that used
/// `name` when another element already used it.
fn record_name(seen: &mut HashMap<String, String>, name: &str, id: &str) -> Option<String> {
    match seen.get(name) {
        Some(first) if first != id => Some(first.clone()),
        Some(_) => None,
        None => {
            seen.insert(name.to_owned(), id.to_owned());
            None
        }
    }
}

/// The prh dictionary of the glossary (spec section 14): `Some(yaml)` when the
/// model has glossary terms with `avoid` words.
///
/// Only `model/index.yaml` and glossary-format files are read, so an error in
/// another domain's file does not stop the lint; an error in a glossary file
/// is returned as a diagnostic.
pub(crate) fn prh(workspace_root: &Path) -> Result<Option<String>, Diagnostics> {
    let Some(opened) = source::open(workspace_root)? else {
        return Ok(None);
    };
    let mut diagnostics = Diagnostics::new();
    let mut rules: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();
    for (offset, path) in opened.sources.iter().enumerate() {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let parsed = match yaml::parse(&text) {
            Ok(parsed) => parsed,
            Err(error) => {
                // A broken file is only ours when its header says so; other
                // domains' syntax errors are ignored by the lint hook.
                if text.contains(FORMAT) {
                    let mut diagnostic = Diagnostic::new(codes::E_MODEL_PARSE, error.message);
                    if let Some(pos) = error.pos {
                        diagnostic = diagnostic.with_span(Span {
                            file: source::relative(workspace_root, path),
                            line: pos.line,
                            column: pos.column,
                        });
                    }
                    diagnostics.push(diagnostic);
                }
                continue;
            }
        };
        if parsed.value.get("format").and_then(Value::as_str) != Some(FORMAT) {
            continue;
        }
        let mut file = match SourceFile::from_text(
            source::relative(workspace_root, path),
            path.clone(),
            &text,
            offset + 1,
        ) {
            Ok(file) => file,
            Err(errors) => {
                diagnostics.extend(errors);
                continue;
            }
        };
        crate::text::check(&file.value, &file.positions, &file.rel, &mut diagnostics);
        file.strip_extensions();
        let validator = yaml::validator(&crate::schema::file_schema::<GlossaryFile>(FORMAT, TITLE));
        let violations = yaml::violations(&validator, &file.value, &file.positions);
        if !violations.is_empty() {
            for violation in violations {
                diagnostics.push(
                    Diagnostic::new(codes::E_MODEL_SCHEMA, violation.message).with_span(Span {
                        file: file.rel.clone(),
                        line: violation.pos.line,
                        column: violation.pos.column,
                    }),
                );
            }
            continue;
        }
        let doc: GlossaryFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };
        for (index, term) in doc.terms.iter().enumerate() {
            let pointer = format!("/terms/{index}");
            if let Some(first) = record_name(&mut seen, &term.name, &term.id) {
                diagnostics.push(file.diag(
                    &format!("{pointer}/term"),
                    codes::E_MODEL_GLOSSARY_DUPLICATE,
                    format!("term `{}` is already used by `{first}`", term.name),
                ));
            }
            for (alias_index, alias) in term.aliases.iter().enumerate() {
                if let Some(first) = record_name(&mut seen, alias, &term.id) {
                    diagnostics.push(file.diag(
                        &format!("{pointer}/aliases/{alias_index}"),
                        codes::E_MODEL_GLOSSARY_DUPLICATE,
                        format!("alias `{alias}` is already used by `{first}`"),
                    ));
                }
            }
        }
        for term in doc.terms {
            let patterns: Vec<String> = term
                .avoid
                .into_iter()
                .filter(|word| !word.trim().is_empty())
                .collect();
            if !patterns.is_empty() {
                rules.push((term.name, patterns));
            }
        }
    }
    if diagnostics.has_errors() {
        return Err(diagnostics);
    }
    if rules.is_empty() {
        return Ok(None);
    }
    Ok(Some(render_prh(&rules)))
}

fn render_prh(rules: &[(String, Vec<String>)]) -> String {
    let mut out = String::from("version: 1\nrules:\n");
    for (expected, patterns) in rules {
        out.push_str("  - expected: ");
        out.push_str(&yaml_scalar(expected));
        out.push_str("\n    patterns:\n");
        for pattern in patterns {
            out.push_str("      - ");
            out.push_str(&yaml_scalar(pattern));
            out.push('\n');
        }
    }
    out
}

/// A YAML scalar: plain when safe, JSON-quoted otherwise (valid YAML too).
fn yaml_scalar(text: &str) -> String {
    let plain = !text.is_empty()
        && !text.starts_with([
            ' ', '\t', '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'',
            '"', '%', '@', '`',
        ])
        && !text.ends_with([' ', '\t'])
        && !text.contains(['\n', '\r', '\t'])
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.chars().next().is_some_and(|c| c.is_ascii_digit())
        && !matches!(
            text,
            "true" | "false" | "null" | "True" | "False" | "Null" | "~"
        );
    if plain {
        text.to_owned()
    } else {
        serde_json::to_string(text).unwrap_or_else(|_| format!("{text:?}"))
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn loads_elements_with_the_term_as_title() {
        let loaded = Ws::new(&["glossary.yaml"])
            .file(
                "model/glossary.yaml",
                "\
format: puzzle-glossary/v1
terms:
  - id: reading
    term: 計測値
    reading: けいそくち
    aliases: [測定値]
    avoid: [読取値]
    definition: A measured value.
",
            )
            .load()
            .unwrap();
        let term = loaded.model.element("reading").unwrap();
        assert_eq!(term.kind, "glossary.term");
        assert_eq!(term.title.as_deref(), Some("計測値"));
        assert_eq!(term.source.line, 3);
        assert_eq!(term.attrs["aliases"], serde_json::json!(["測定値"]));
    }

    #[test]
    fn shared_terms_and_aliases_are_reported() {
        let errors = Ws::new(&["glossary.yaml"])
            .file(
                "model/glossary.yaml",
                "\
format: puzzle-glossary/v1
terms:
  - id: a
    term: 計測値
    aliases: [測定値]
  - id: b
    term: 測定値
    aliases: [計測値, 別名]
  - id: c
    term: 別の語
    aliases: [別名, 別名2]
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_GLOSSARY_DUPLICATE, 7),
                (codes::E_MODEL_GLOSSARY_DUPLICATE, 8),
                (codes::E_MODEL_GLOSSARY_DUPLICATE, 11),
            ]
        );
    }

    fn workspace(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, body) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        dir
    }

    const INDEX: &str = "format: puzzle-model/v1\nid: demo\ntitle: Demo\nsources:\n  - glossary.yaml\n  - other.yaml\n";

    #[test]
    fn prh_lists_only_terms_with_avoid_words() {
        let dir = workspace(&[
            ("model/index.yaml", INDEX),
            (
                "model/glossary.yaml",
                "format: puzzle-glossary/v1\nterms:\n  - id: gateway\n    term: ゲートウェイ\n    avoid: [ゲートウエイ, ゲイトウェイ]\n  - id: reading\n    term: 計測値\n    avoid: []\n",
            ),
            (
                "model/other.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-1, text: Broken group, group: NOPE}\n",
            ),
        ]);
        let dictionary = super::prh(dir.path()).unwrap().unwrap();
        assert_eq!(
            dictionary,
            "\
version: 1
rules:
  - expected: ゲートウェイ
    patterns:
      - ゲートウエイ
      - ゲイトウェイ
"
        );
    }

    #[test]
    fn prh_is_none_without_glossary_terms() {
        let dir = workspace(&[
            ("model/index.yaml", INDEX),
            (
                "model/other.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-1, text: A}\n",
            ),
        ]);
        assert!(super::prh(dir.path()).unwrap().is_none());
    }

    #[test]
    fn prh_reports_errors_of_glossary_files_only() {
        let broken_parse = workspace(&[
            ("model/index.yaml", INDEX),
            (
                "model/glossary.yaml",
                "format: puzzle-glossary/v1\nterms: [\n",
            ),
        ]);
        let errors = super::prh(broken_parse.path()).unwrap_err();
        assert!(errors.iter().all(|d| d.code == codes::E_MODEL_PARSE));

        let bad_schema = workspace(&[
            ("model/index.yaml", INDEX),
            (
                "model/glossary.yaml",
                "format: puzzle-glossary/v1\nterms:\n  - {id: a, term: A, colour: red}\n",
            ),
        ]);
        let errors = super::prh(bad_schema.path()).unwrap_err();
        assert!(errors.iter().all(|d| d.code == codes::E_MODEL_SCHEMA));

        let duplicate = workspace(&[
            ("model/index.yaml", INDEX),
            (
                "model/glossary.yaml",
                "format: puzzle-glossary/v1\nterms:\n  - {id: a, term: 同じ}\n  - {id: b, term: 同じ}\n",
            ),
        ]);
        let errors = super::prh(duplicate.path()).unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_GLOSSARY_DUPLICATE, 4)]
        );
    }
}
