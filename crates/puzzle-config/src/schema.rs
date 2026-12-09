//! JSON Schema of the configuration files, derived from the types `load` reads.

use schemars::schema_for;
use serde_json::{Value, json};

use crate::profile::{PROFILE_VERSION, Profile};
use crate::targets::TargetsFile;

/// Which file a schema describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaKind {
    /// `config/build-profile.toml`, version 2.
    Profile,
    /// `build-targets.toml`.
    Targets,
}

/// The JSON Schema (draft 2020-12) of a configuration file. Both are exact:
/// unknown keys are rejected, as `load` does.
pub fn schema(kind: SchemaKind) -> Value {
    match kind {
        SchemaKind::Profile => {
            let mut schema = to_value(schema_for!(Profile));
            schema["title"] = json!("Puzzle build profile, version 2");
            schema["required"] = json!(["version"]);
            schema["properties"]["version"] = json!({
                "description": "The profile version.",
                "const": PROFILE_VERSION,
            });
            schema
        }
        SchemaKind::Targets => {
            let mut schema = to_value(schema_for!(TargetsFile));
            schema["title"] = json!("Puzzle build targets");
            schema["required"] = json!(["targets"]);
            schema
        }
    }
}

#[allow(clippy::expect_used, reason = "invariant: a schema is JSON")]
fn to_value(schema: schemars::Schema) -> Value {
    serde_json::to_value(schema).expect("a schema is JSON")
}
