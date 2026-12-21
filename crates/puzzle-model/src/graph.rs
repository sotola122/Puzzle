//! Model-wide rules on the element graph: unique ids, link targets and kinds,
//! and variant ids.

use std::collections::HashSet;

use puzzle_diag::{Diagnostic, Diagnostics, codes, slash_path};

use crate::domains::Pending;
use crate::model::{Model, Rel};

/// The kind `verifies` and `satisfies` links must point at.
pub(crate) const REQUIREMENT_KIND: &str = crate::domains::requirements::KIND;

/// Checks the ids, links and variants of a reindexed model. `pending` is
/// parallel to `model.elements`. When `suppress_links` is true, a file was
/// skipped and the link diagnostics are omitted because that file may hold
/// the missing targets.
pub(crate) fn validate(
    model: &Model,
    pending: &[Pending],
    suppress_links: bool,
    out: &mut Diagnostics,
) {
    for (index, element) in model.elements.iter().enumerate() {
        let first = model.by_id[&element.id];
        if first != index {
            let original = &model.elements[first].source;
            out.push(
                Diagnostic::new(
                    codes::E_MODEL_ID_DUPLICATE,
                    format!("id `{}` is already used", element.id),
                )
                .with_span(model.span_at(index, ""))
                .with_hint(format!(
                    "first defined at {}:{}",
                    slash_path(&original.file),
                    original.line
                )),
            );
        }
    }

    if !suppress_links {
        for (index, element) in model.elements.iter().enumerate() {
            let meta = &model.meta[index];
            let pointers = &pending[index].link_pointers;
            for (number, link) in element.links.iter().enumerate() {
                let span = pointers.get(number).map_or_else(
                    || model.span_at(index, ""),
                    |pointer| model.span_in(meta.file, pointer),
                );
                match model.element(&link.to) {
                    None => out.push(
                        Diagnostic::new(
                            codes::E_MODEL_LINK_UNKNOWN,
                            format!("`{}` link to unknown id `{}`", link.rel.as_str(), link.to),
                        )
                        .with_span(span),
                    ),
                    Some(target)
                        if matches!(link.rel, Rel::Verifies | Rel::Satisfies)
                            && target.kind != REQUIREMENT_KIND =>
                    {
                        out.push(
                            Diagnostic::new(
                                codes::E_MODEL_LINK_KIND,
                                format!(
                                    "`{}` must point to a requirement; `{}` is a {}",
                                    link.rel.as_str(),
                                    link.to,
                                    target.kind
                                ),
                            )
                            .with_span(span),
                        );
                    }
                    Some(_) => {}
                }
            }
        }
    }

    let known: HashSet<&str> = model
        .variants
        .iter()
        .map(|variant| variant.id.as_str())
        .collect();
    for (index, element) in model.elements.iter().enumerate() {
        let Some(variants) = &element.variants else {
            continue;
        };
        let meta = &model.meta[index];
        for (number, variant) in variants.iter().enumerate() {
            if !known.contains(variant.as_str()) {
                let pointer = format!("{}/{number}", pending[index].variants_pointer);
                let mut names: Vec<&str> = known.iter().copied().collect();
                names.sort_unstable();
                let declared = if names.is_empty() {
                    "none are declared in model/index.yaml".to_owned()
                } else {
                    format!("declared: {}", names.join(", "))
                };
                out.push(
                    Diagnostic::new(
                        codes::E_MODEL_VARIANT_UNKNOWN,
                        format!("unknown variant `{variant}`; {declared}"),
                    )
                    .with_span(model.span_in(meta.file, &pointer)),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn duplicate_id_is_placed_on_the_second_with_the_first_as_hint() {
        let errors = Ws::new(&["a.yaml", "b.yaml"])
            .file(
                "model/a.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n",
            )
            .file(
                "model/b.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-NET-001, text: B}\n  - {id: REQ-PWR-001, text: C}\n",
            )
            .load()
            .unwrap_err();
        let diagnostic = errors.iter().next().unwrap();
        assert_eq!(diagnostic.code, codes::E_MODEL_ID_DUPLICATE);
        let span = diagnostic.span.as_ref().unwrap();
        assert_eq!(
            (puzzle_diag::slash_path(&span.file).as_str(), span.line),
            ("model/b.yaml", 4)
        );
        assert_eq!(
            diagnostic.hint.as_deref(),
            Some("first defined at model/a.yaml:3")
        );
    }

    #[test]
    fn link_to_unknown_id_and_wrong_kind() {
        let errors = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-001
    text: A
    links:
      refines: [REQ-PWR-999]
  - id: REQ-PWR-002
    text: B
",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .with_element(
                "sys/PWR-002",
                "test.item",
                &[(crate::Rel::Verifies, "sys/PWR-001")],
            )
            .load()
            .unwrap_err();
        let found: Vec<_> = codes_and_lines(&errors)
            .into_iter()
            .filter(|(code, _)| code.starts_with("E_"))
            .map(|(code, _)| code)
            .collect();
        assert_eq!(
            found,
            [codes::E_MODEL_LINK_UNKNOWN, codes::E_MODEL_LINK_KIND]
        );
        let unknown = errors
            .iter()
            .find(|d| d.code == codes::E_MODEL_LINK_UNKNOWN)
            .unwrap();
        assert_eq!(unknown.span.as_ref().unwrap().line, 6);
    }

    #[test]
    fn link_errors_are_suppressed_when_a_file_was_skipped() {
        let errors = Ws::new(&["requirements.yaml", "broken.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-001
    text: A
    links:
      refines: [REQ-PWR-999]
",
            )
            .file(
                "model/broken.yaml",
                "format: puzzle-requirements/v1
requirements:
  - id: REQ-PWR-002
    text: B
    colour: red
",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .load()
            .unwrap_err();
        let found = codes_and_lines(&errors);
        assert!(
            found.iter().all(|(code, _)| *code == codes::E_MODEL_SCHEMA),
            "{found:?}"
        );
        assert!(found.iter().any(|(code, _)| *code == codes::E_MODEL_SCHEMA));
    }

    #[test]
    fn unknown_variant_is_placed_on_the_variant() {
        let errors = Ws::new(&["requirements.yaml"])
            .variants(&["std", "pro"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - id: REQ-PWR-001\n    text: A\n    variants:\n      - std\n      - lite\n",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_VARIANT_UNKNOWN, 7)]
        );
        assert!(
            errors
                .iter()
                .next()
                .unwrap()
                .message
                .contains("declared: pro, std")
        );
    }
}
