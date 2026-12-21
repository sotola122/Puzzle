//! The load pipeline: index → every file (each domain's `load`) → ID table →
//! links and variants → each domain's `check` → text hygiene.

use std::collections::HashMap;
use std::path::Path;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};

use crate::Loaded;
use crate::docs::DocIndex;
use crate::domains::{self, CheckCx, Draft, LoadCx};
use crate::model::{FileInfo, Link, Model, Variant};
use crate::source::{self, SourceFile};
use crate::yaml;

/// Loads the model of the workspace at `root`. `extra` elements are added
/// after every file, as if written in `index.yaml` (tests use it to add
/// elements of domains they do not exercise).
pub(crate) fn run(
    root: &Path,
    docs: &dyn DocIndex,
    extra: &[Draft],
) -> Result<Loaded, Diagnostics> {
    let Some(opened) = source::open(root)? else {
        return Ok(Loaded {
            model: Model::default(),
            diagnostics: Diagnostics::new(),
        });
    };
    let mut diagnostics = opened.diagnostics;
    let mut hygiene = opened.hygiene;
    let mut cx = LoadCx::default();
    let mut model = Model {
        present: true,
        id: opened.def.id.clone(),
        title: opened.def.title.clone(),
        variants: opened
            .def
            .variants
            .iter()
            .map(|variant| Variant {
                id: variant.id.clone(),
                title: variant.title.clone().unwrap_or_else(|| variant.id.clone()),
            })
            .collect(),
        files: vec![opened.index.path.clone()],
        sources: vec![FileInfo {
            rel: opened.index.rel.clone(),
            positions: opened.index.positions.clone(),
        }],
        ..Model::default()
    };

    let mut skipped = false;
    let mut validators: HashMap<&'static str, jsonschema::Validator> = HashMap::new();
    for path in &opened.sources {
        let index = model.files.len();
        model.files.push(path.clone());
        let mut file = match SourceFile::read(root, path, index) {
            Ok(file) => file,
            Err(errors) => {
                skipped = true;
                model.sources.push(FileInfo {
                    rel: source::relative(root, path),
                    positions: yaml::Positions::default(),
                });
                diagnostics.extend(errors);
                continue;
            }
        };
        model.sources.push(FileInfo {
            rel: file.rel.clone(),
            positions: file.positions.clone(),
        });
        let Some(domain) = domains::detect(&file.value) else {
            skipped = true;
            let pointer = if file.value.get("format").is_some() {
                "/format"
            } else {
                ""
            };
            diagnostics.push(file.diag(
                pointer,
                codes::E_MODEL_FORMAT,
                "unknown file format: expected `format: puzzle-<domain>/v1`, `openapi: 3.0.x|3.1.x` or `asyncapi: 3.0.x`",
            ));
            continue;
        };
        if domain.text_checked() {
            crate::text::check(&file.value, &file.positions, &file.rel, &mut hygiene);
        }
        file.strip_extensions();
        let validator = validators
            .entry(domain.name())
            .or_insert_with(|| yaml::validator(&domain.schema()));
        let violations = yaml::violations(validator, &file.value, &file.positions);
        if !violations.is_empty() {
            skipped = true;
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
        let first = cx.elements.len();
        domain.load(&file, &mut cx);
        cx.attach_extensions(&file, first);
        cx.sources.push(domains::LoadedSource {
            rel: file.rel.clone(),
            value: std::mem::take(&mut file.value),
        });
    }
    for draft in extra {
        cx.add(&opened.index, draft.clone());
    }

    diagnostics.extend(std::mem::take(&mut cx.diagnostics));
    model.elements = cx.elements;
    model.meta = cx.meta;
    model.reindex();
    crate::graph::validate(&model, &cx.pending, skipped, &mut diagnostics);
    domains::test::add_item_links(&mut model);

    let mut check = CheckCx::new(&model);
    check.sources = std::mem::take(&mut cx.sources);
    for domain in domains::DOMAINS {
        domain.check(&model, docs, &mut check);
    }
    let CheckCx {
        diagnostics: found,
        deferred,
        attrs,
        documents,
        links,
        ..
    } = check;
    diagnostics.extend(found);
    for (index, key, value) in attrs {
        if let serde_json::Value::Object(map) = &mut model.elements[index].attrs {
            map.insert(key, value);
        }
    }
    for (from, rel, to) in links {
        if let Some(index) = model.index_of(&from) {
            model.elements[index].links.push(Link { rel, to });
        }
    }
    model.reindex();
    model.documents = documents.into_iter().collect();
    diagnostics.extend(hygiene);
    if !diagnostics.has_errors() {
        diagnostics.extend(deferred);
    }

    if diagnostics.has_errors() {
        Err(diagnostics)
    } else {
        Ok(Loaded { model, diagnostics })
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::{codes, slash_path};

    #[test]
    fn no_index_is_an_empty_model() {
        let ws = Ws::new(&[]);
        let loaded = crate::load(ws.root(), ws.docs()).unwrap();
        assert!(loaded.model.elements().is_empty());
        assert!(loaded.model.files().is_empty());
    }

    #[test]
    fn unknown_format_and_syntax_errors_name_file_and_line() {
        let errors = Ws::new(&["a.yaml", "b.yaml", "c.json"])
            .file("model/a.yaml", "format: puzzle-widgets/v1\n")
            .file(
                "model/b.yaml",
                "format: puzzle-requirements/v1\nrequirements: [\n",
            )
            .file(
                "model/c.json",
                "{\"format\": \"puzzle-requirements/v1\", \"requirements\": []}",
            )
            .load()
            .unwrap_err();
        let found: Vec<_> = errors
            .iter()
            .map(|d| {
                let span = d.span.as_ref().unwrap();
                (d.code, slash_path(&span.file), span.line)
            })
            .collect();
        assert_eq!(
            found[0],
            (codes::E_MODEL_FORMAT, "model/a.yaml".to_owned(), 1)
        );
        assert_eq!(
            (found[1].0, found[1].1.as_str()),
            (codes::E_MODEL_PARSE, "model/b.yaml")
        );
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn schema_violations_are_all_reported_with_instance_paths() {
        let errors = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "\
format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-001
    text: A
    colour: red
  - id: REQ-PWR-002
    status: done
    links: {blocks: [REQ-PWR-001]}
",
            )
            .load()
            .unwrap_err();
        assert!(errors.iter().all(|d| d.code == codes::E_MODEL_SCHEMA));
        let messages: Vec<(&str, u32)> = errors
            .iter()
            .map(|d| (d.message.as_str(), d.span.as_ref().unwrap().line))
            .collect();
        assert!(
            messages
                .iter()
                .any(|(m, line)| m.starts_with("/requirements/0: ") && *line == 5),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|(m, line)| m.starts_with("/requirements/1/status: ") && *line == 7),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|(m, _)| m.starts_with("/requirements/1: ") && m.contains("text")),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|(m, line)| m.starts_with("/requirements/1/links: ") && *line == 8),
            "{messages:?}"
        );
    }

    #[test]
    fn extension_keys_skip_the_schema_and_land_on_the_element() {
        let loaded = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "\
format: puzzle-requirements/v1
x-reviewed: 2026-01-01
requirements:
  - id: REQ-PWR-001
    text: A
    x-owner: power
    links:
      refines: []
      x-note: none yet
",
            )
            .load()
            .unwrap();
        let element = loaded.model.element("REQ-PWR-001").unwrap();
        assert_eq!(element.extensions["x-owner"], "power");
        assert_eq!(element.extensions["links/x-note"], "none yet");
        assert!(element.attrs.get("x-owner").is_none());
        assert_eq!(element.extensions.len(), 2);
    }

    #[test]
    fn warnings_do_not_fail_the_load_but_errors_carry_them() {
        let errors = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n  - {id: REQ-PWR-002, text: \"TODO(team)\"}\n",
            )
            .with_test_element("sys/PWR-001", &[])
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::W_MODEL_REQ_UNVERIFIED, 3),
                (codes::W_MODEL_REQ_UNVERIFIED, 4),
                (codes::E_MODEL_TODO, 4)
            ]
        );
    }

    #[test]
    fn model_files_are_index_then_sources_in_load_order() {
        let ws = Ws::new(&["b.yaml", "a.yaml"])
            .file("model/a.yaml", "format: puzzle-requirements/v1\n")
            .file("model/b.yaml", "format: puzzle-requirements/v1\n");
        let model = ws.model();
        let names: Vec<String> = model
            .files()
            .iter()
            .map(|p| slash_path(p.strip_prefix(ws.root()).unwrap()))
            .collect();
        assert_eq!(names, ["model/index.yaml", "model/b.yaml", "model/a.yaml"]);
    }
}
