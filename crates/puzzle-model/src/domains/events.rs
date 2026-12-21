//! `puzzle-events/v1` (spec section 12): error and status events with their
//! codes, source components and indications.
//!
//! A valid `source` also becomes a `relates-to` link, so the graph validates
//! that the target exists and `export`/`show` show the connection.

use std::collections::HashMap;

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Model, Rel};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-events/v1";
pub(crate) const KIND: &str = "events.event";

/// A `puzzle-events/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct EventsFile {
    /// `puzzle-events/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    events: Vec<Event>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs after loading; the struct defines the schema"
)]
struct Event {
    id: String,
    code: EventCode,
    title: String,
    severity: Severity,
    /// A `software.component` or `hardware.component` id.
    source: String,
    #[serde(default)]
    cause: Option<String>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    indications: Vec<Indication>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

/// An event code: an integer or a `"0x…"` string.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum EventCode {
    Number(#[schemars(range(min = 0))] i64),
    Hex(#[schemars(regex(pattern = r"^0[xX][0-9A-Fa-f]+$"))] String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum Severity {
    Info,
    Warning,
    Error,
    Fatal,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(dead_code, reason = "the struct defines the schema")]
struct Indication {
    kind: IndicationKind,
    #[serde(default)]
    value: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "variants are read through deserialization")]
enum IndicationKind {
    Led,
    Log,
    Notify,
    Display,
    Buzzer,
}

/// The numeric value of an event code (`0x10` or `"0x10"`).
fn code_number(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => {
            let digits = text
                .strip_prefix("0x")
                .or_else(|| text.strip_prefix("0X"))?;
            i64::from_str_radix(digits, 16).ok()
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Events;

impl Domain for Events {
    fn name(&self) -> &'static str {
        "events"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<EventsFile>(FORMAT, "Puzzle events (puzzle-events/v1)")
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: EventsFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, event) in doc.events.iter().enumerate() {
            let pointer = format!("/events/{index}");
            cx.add(
                file,
                Draft::new(&pointer, &event.id, KIND)
                    .title(Some(event.title.clone()))
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(event.variants.clone())
                    .links(event.links.as_ref())
                    .link(
                        Rel::RelatesTo,
                        event.source.clone(),
                        format!("{pointer}/source"),
                    ),
            );
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        let mut codes_seen: HashMap<i64, String> = HashMap::new();
        for event in model.of_kind(KIND) {
            if let Some(code) = event.attrs.get("code").and_then(code_number) {
                if let Some(first) = codes_seen.get(&code).cloned() {
                    cx.error(
                        &event.id,
                        "/code",
                        codes::E_MODEL_EVENT_CODE,
                        format!("event code 0x{code:X} is already used by `{first}`"),
                    );
                } else {
                    codes_seen.insert(code, event.id.clone());
                }
            }
            if let Some(source) = event.attrs.get("source").and_then(Value::as_str)
                && let Some(target) = model.element(source)
                && !matches!(
                    target.kind.as_str(),
                    "software.component" | "hardware.component"
                )
            {
                cx.error(
                    &event.id,
                    "/source",
                    codes::E_MODEL_LINK_UNKNOWN,
                    format!(
                        "event source `{source}` is a {}, not a software.component or hardware.component",
                        target.kind
                    ),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Rel;
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn loads_elements_and_links_the_source() {
        let loaded = Ws::new(&["events.yaml"])
            .file(
                "model/events.yaml",
                "\
format: puzzle-events/v1
events:
  - id: boot-fail
    code: 0x10
    title: Boot failed
    severity: error
    source: sensor.sht40
    cause: No answer.
    action: Retry.
    indications:
      - {kind: led, value: red}
",
            )
            .with_element("sensor.sht40", "software.component", &[])
            .load()
            .unwrap();
        let event = loaded.model.element("boot-fail").unwrap();
        assert_eq!(event.kind, "events.event");
        assert_eq!(event.title.as_deref(), Some("Boot failed"));
        assert_eq!(event.source.line, 3);
        assert_eq!(
            event.links,
            [crate::Link {
                rel: Rel::RelatesTo,
                to: "sensor.sht40".to_owned(),
            }]
        );
    }

    #[test]
    fn duplicate_code_and_wrong_source_kind_are_reported() {
        let errors = Ws::new(&["events.yaml"])
            .file(
                "model/events.yaml",
                "\
format: puzzle-events/v1
events:
  - id: first
    code: 0x10
    title: First
    severity: error
    source: sensor.sht40
  - id: second
    code: \"0x10\"
    title: Second
    severity: warning
    source: main
",
            )
            .with_element("sensor.sht40", "software.component", &[])
            .with_element("main", "requirements.requirement", &[])
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_EVENT_CODE, 9),
                (codes::E_MODEL_LINK_UNKNOWN, 12),
            ]
        );
    }

    #[test]
    fn unknown_source_is_a_link_error_on_the_source_line() {
        let errors = Ws::new(&["events.yaml"])
            .file(
                "model/events.yaml",
                "\
format: puzzle-events/v1
events:
  - id: first
    code: 1
    title: First
    severity: info
    source: nope
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_LINK_UNKNOWN, 7)]);
    }
}
