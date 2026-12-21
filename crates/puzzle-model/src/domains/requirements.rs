//! `puzzle-requirements/v1` (spec section 6): requirements with an optional
//! ID pattern and groups. The reference implementation of a domain.

use std::collections::HashSet;

use puzzle_diag::codes;
use regex::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Model, Rel};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-requirements/v1";
pub(crate) const KIND: &str = "requirements.requirement";

/// A `puzzle-requirements/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RequirementsFile {
    /// `puzzle-requirements/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    /// A regular expression every requirement id of this file must match as
    /// a whole.
    #[serde(default)]
    id_pattern: Option<String>,
    /// The groups the requirements of this file may name.
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    requirements: Vec<Requirement>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "the title is shown by views through attrs; the struct defines the schema"
)]
struct Group {
    id: String,
    title: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Requirement {
    id: String,
    /// A group of this file.
    #[serde(default)]
    group: Option<String>,
    /// The requirement; inline Markdown is allowed.
    text: String,
    #[serde(default)]
    status: Status,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default)]
    rationale: Option<String>,
    /// How an `open` requirement gets resolved.
    #[serde(default)]
    resolution: Option<String>,
    /// How a `tbd` or `out-of-scope` requirement is handled.
    #[serde(default)]
    disposition: Option<String>,
    /// The variants the requirement applies to; every variant when omitted.
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Status {
    #[default]
    Approved,
    Draft,
    Open,
    Tbd,
    OutOfScope,
}

impl Status {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Status::Approved => "approved",
            Status::Draft => "draft",
            Status::Open => "open",
            Status::Tbd => "tbd",
            Status::OutOfScope => "out-of-scope",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Requirements;

impl Domain for Requirements {
    fn name(&self) -> &'static str {
        "requirements"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<RequirementsFile>(
            FORMAT,
            "Puzzle requirements (puzzle-requirements/v1)",
        )
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: RequirementsFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        let pattern = doc.id_pattern.as_deref().and_then(|source| {
            Regex::new(&format!("^(?:{source})$"))
                .map_err(|error| {
                    cx.error(
                        file,
                        "/id-pattern",
                        codes::E_MODEL_SCHEMA,
                        format!("id-pattern is not a valid regular expression: {error}"),
                    );
                })
                .ok()
        });
        let mut groups = HashSet::new();
        for (index, group) in doc.groups.iter().enumerate() {
            if !groups.insert(group.id.as_str()) {
                cx.error(
                    file,
                    &format!("/groups/{index}/id"),
                    codes::E_MODEL_ID_DUPLICATE,
                    format!("group `{}` is defined twice", group.id),
                );
            }
        }
        for (index, requirement) in doc.requirements.iter().enumerate() {
            let pointer = format!("/requirements/{index}");
            if let (Some(regex), Some(source)) = (&pattern, &doc.id_pattern)
                && !regex.is_match(&requirement.id)
            {
                cx.error(
                    file,
                    &format!("{pointer}/id"),
                    codes::E_MODEL_ID_FORMAT,
                    format!(
                        "requirement id `{}` does not match id-pattern `{source}`",
                        requirement.id
                    ),
                );
            }
            if let Some(group) = &requirement.group
                && !groups.contains(group.as_str())
            {
                cx.error(
                    file,
                    &format!("{pointer}/group"),
                    codes::E_MODEL_REF_UNKNOWN,
                    format!("unknown group `{group}`; define it under `groups` of this file"),
                );
            }
            let mut attrs = file.attrs(&pointer, &["id", "variants", "links"]);
            attrs["status"] = Value::from(requirement.status.as_str());
            cx.add(
                file,
                Draft::new(&pointer, &requirement.id, KIND)
                    .title(Some(requirement.text.clone()))
                    .attrs(attrs)
                    .variants(requirement.variants.clone())
                    .links(requirement.links.as_ref()),
            );
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        if !model
            .elements()
            .iter()
            .any(|element| element.kind.starts_with("test."))
        {
            return;
        }
        for requirement in model.of_kind(KIND) {
            let approved = requirement.attrs.get("status").and_then(Value::as_str)
                == Some(Status::Approved.as_str());
            if approved
                && !model
                    .incoming(&requirement.id)
                    .any(|(rel, _)| rel == Rel::Verifies)
            {
                cx.error(
                    &requirement.id,
                    "",
                    codes::W_MODEL_REQ_UNVERIFIED,
                    format!(
                        "approved requirement `{}` has no test that verifies it",
                        requirement.id
                    ),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    const REQS: &str = "\
format: puzzle-requirements/v1
id-pattern: 'REQ-[A-Z]+-\\d{3}'
groups:
  - id: PWR
    title: Power
requirements:
  - id: REQ-PWR-001
    group: PWR
    text: The gateway starts within 2 s.
  - id: REQ-PWR-002
    group: NET
    text: Unknown group.
  - id: PWR-3
    text: Bad id.
";

    #[test]
    fn id_pattern_and_group_are_checked() {
        let errors = Ws::new(&["requirements.yaml"])
            .file("model/requirements.yaml", REQS)
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_REF_UNKNOWN, 11),
                (codes::E_MODEL_ID_FORMAT, 13)
            ]
        );
    }

    #[test]
    fn status_defaults_to_approved_and_text_is_the_title() {
        let loaded = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - id: REQ-PWR-001\n    text: Starts fast.\n    priority: must\n",
            )
            .load()
            .unwrap();
        let element = loaded.model.element("REQ-PWR-001").unwrap();
        assert_eq!(element.kind, "requirements.requirement");
        assert_eq!(element.title.as_deref(), Some("Starts fast."));
        assert_eq!(element.attrs["status"], "approved");
        assert_eq!(element.attrs["priority"], "must");
        assert!(element.attrs.get("id").is_none());
        assert_eq!(element.source.line, 3);
    }

    #[test]
    fn unverified_requirement_warns_only_when_tests_exist() {
        let without_tests = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n",
            )
            .load()
            .unwrap();
        assert!(without_tests.diagnostics.is_empty());

        let loaded = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n  - {id: REQ-PWR-002, text: B, status: draft}\n",
            )
            .with_test_element("sys/PWR-001", &[])
            .load()
            .unwrap();
        assert_eq!(
            codes_and_lines(&loaded.diagnostics),
            [(codes::W_MODEL_REQ_UNVERIFIED, 3)]
        );

        let verified = Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n",
            )
            .with_test_element("sys/PWR-001", &["REQ-PWR-001"])
            .load()
            .unwrap();
        assert!(verified.diagnostics.is_empty());
    }
}
