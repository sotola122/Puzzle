//! `puzzle-hazards/v1` (spec section 12): hazards (FMEA) with risk priority
//! numbers and `mitigated-by` links.

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Model, Rel};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-hazards/v1";
pub(crate) const KIND: &str = "hazards.hazard";

/// A `puzzle-hazards/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct HazardsFile {
    /// `puzzle-hazards/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    hazards: Vec<Hazard>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Hazard {
    id: String,
    /// The failure mode.
    title: String,
    cause: String,
    effect: String,
    /// Severity, 1 to 10.
    #[schemars(range(min = 1, max = 10))]
    severity: u8,
    /// Occurrence, 1 to 10.
    #[schemars(range(min = 1, max = 10))]
    occurrence: u8,
    /// Detection, 1 to 10.
    #[schemars(range(min = 1, max = 10))]
    detection: u8,
    /// The elements that mitigate the hazard (`mitigated-by` links).
    #[serde(default)]
    mitigations: Vec<String>,
    /// The risk assessment after the mitigations.
    #[serde(default)]
    residual: Option<Residual>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Residual {
    #[schemars(range(min = 1, max = 10))]
    severity: u8,
    #[schemars(range(min = 1, max = 10))]
    occurrence: u8,
    #[schemars(range(min = 1, max = 10))]
    detection: u8,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Hazards;

impl Domain for Hazards {
    fn name(&self) -> &'static str {
        "hazards"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<HazardsFile>(FORMAT, "Puzzle hazards (puzzle-hazards/v1)")
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: HazardsFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, hazard) in doc.hazards.iter().enumerate() {
            let pointer = format!("/hazards/{index}");
            let attrs = file.attrs(&pointer, &["id", "variants", "links"]);
            let mut draft = Draft::new(&pointer, &hazard.id, KIND)
                .title(Some(hazard.title.clone()))
                .attrs(attrs)
                .variants(hazard.variants.clone())
                .links(hazard.links.as_ref());
            for (number, mitigation) in hazard.mitigations.iter().enumerate() {
                draft = draft.link(
                    Rel::MitigatedBy,
                    mitigation,
                    format!("{pointer}/mitigations/{number}"),
                );
            }
            cx.add(file, draft);
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        for hazard in model.of_kind(KIND) {
            let number = |key: &str| {
                hazard
                    .attrs
                    .get(key)
                    .and_then(Value::as_i64)
                    .unwrap_or_default()
            };
            let rpn = number("severity") * number("occurrence") * number("detection");
            cx.set_attr(&hazard.id, "rpn", json!(rpn));
            if let Some(residual) = hazard.attrs.get("residual")
                && let Some(object) = residual.as_object()
            {
                let part = |key: &str| object.get(key).and_then(Value::as_i64).unwrap_or_default();
                let residual_rpn = part("severity") * part("occurrence") * part("detection");
                cx.set_attr(&hazard.id, "residual-rpn", json!(residual_rpn));
            }
            let mitigated = hazard.links.iter().any(|link| link.rel == Rel::MitigatedBy);
            if !mitigated {
                cx.error(
                    &hazard.id,
                    "",
                    codes::W_MODEL_HAZARD_UNMITIGATED,
                    format!("hazard `{}` has no mitigation", hazard.id),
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
    fn computes_rpn_and_residual_rpn_and_links_mitigations() {
        let loaded = Ws::new(&["hazards.yaml"])
            .file(
                "model/hazards.yaml",
                "\
format: puzzle-hazards/v1
hazards:
  - id: HZ-1
    title: Stuck high
    cause: Bus lockup.
    effect: Stale value.
    severity: 8
    occurrence: 3
    detection: 4
    mitigations: [REQ-1]
    residual:
      severity: 8
      occurrence: 1
      detection: 2
    status: mitigated
",
            )
            .with_element("REQ-1", "requirements.requirement", &[])
            .load()
            .unwrap();
        let element = loaded.model.element("HZ-1").unwrap();
        assert_eq!(element.kind, "hazards.hazard");
        assert_eq!(element.title.as_deref(), Some("Stuck high"));
        assert_eq!(element.attrs["rpn"].as_i64(), Some(96));
        assert_eq!(element.attrs["residual-rpn"].as_i64(), Some(16));
        assert_eq!(element.attrs["status"], "mitigated");
        assert!(
            element
                .links
                .iter()
                .any(|link| link.rel == crate::Rel::MitigatedBy && link.to == "REQ-1")
        );
        assert_eq!(element.source.line, 3);
    }

    #[test]
    fn unknown_mitigation_is_a_link_error_on_its_line() {
        let errors = Ws::new(&["hazards.yaml"])
            .file(
                "model/hazards.yaml",
                "\
format: puzzle-hazards/v1
hazards:
  - id: HZ-1
    title: Stuck high
    cause: Bus lockup.
    effect: Stale value.
    severity: 8
    occurrence: 3
    detection: 4
    mitigations: [REQ-404]
    residual: {severity: 8, occurrence: 1, detection: 2}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_LINK_UNKNOWN, 10)]
        );
    }

    #[test]
    fn severity_occurrence_and_detection_are_one_to_ten() {
        let errors = Ws::new(&["hazards.yaml"])
            .file(
                "model/hazards.yaml",
                "\
format: puzzle-hazards/v1
hazards:
  - id: HZ-1
    title: Out of range
    cause: C
    effect: E
    severity: 11
    occurrence: 0
    detection: 4
",
            )
            .load()
            .unwrap_err();
        assert!(errors.iter().all(|d| d.code == codes::E_MODEL_SCHEMA));
    }

    #[test]
    fn hazard_without_mitigations_warns() {
        let loaded = Ws::new(&["hazards.yaml"])
            .file(
                "model/hazards.yaml",
                "\
format: puzzle-hazards/v1
hazards:
  - id: HZ-1
    title: Unmitigated
    cause: C
    effect: E
    severity: 4
    occurrence: 2
    detection: 3
    mitigations: []
",
            )
            .load()
            .unwrap();
        assert_eq!(
            codes_and_lines(&loaded.diagnostics),
            [(codes::W_MODEL_HAZARD_UNMITIGATED, 3)]
        );
    }
}
