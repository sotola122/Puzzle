//! `build-targets.toml`: the list of documents a workspace builds.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{parse_table, toml_diagnostic};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TargetsFile {
    defaults: Option<RawDefaults>,
    #[serde(default)]
    #[schemars(length(min = 1))]
    targets: Vec<RawTarget>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawDefaults {
    profile: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawTarget {
    #[schemars(regex(pattern = r"^[a-z0-9-]+$"))]
    id: String,
    root: String,
    profile: Option<String>,
    #[schemars(regex(pattern = r"\.pdf$"))]
    output: Option<String>,
    enabled: Option<bool>,
}

/// One enabled target as written, with `root` and `output` checked and
/// normalized (workspace-relative, `/`-separated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TargetDef {
    pub id: String,
    pub root: PathBuf,
    pub profile: Option<String>,
    pub output: PathBuf,
}

#[derive(Debug)]
pub(crate) struct TargetDefs {
    pub default_profile: Option<String>,
    /// Enabled targets, in file order.
    pub targets: Vec<TargetDef>,
}

/// A path written relative to the workspace: no root, no drive, no `..`.
/// Returns the `/`-joined components with `.` and empty parts dropped.
pub(crate) fn normalize_relative(value: &str) -> Option<String> {
    let slashed = value.replace('\\', "/");
    if slashed.starts_with('/') || (slashed.len() >= 2 && slashed.as_bytes()[1] == b':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in slashed.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn schema(message: String) -> Diagnostic {
    Diagnostic::new(codes::E_CONFIG_SCHEMA, message)
}

pub(crate) fn parse(path: &Path, text: &str) -> Result<TargetDefs, Diagnostics> {
    parse_table(path, text)?;
    let file: TargetsFile = toml::from_str(text)
        .map_err(|e| toml_diagnostic(path, text, &e, codes::E_CONFIG_SCHEMA))?;

    let mut problems = Diagnostics::new();
    if file.targets.is_empty() {
        problems.push(
            schema(format!(
                "{}: at least one [[targets]] entry is required",
                path.display()
            ))
            .with_hint("add [[targets]] with an `id` and a `root`"),
        );
    }

    let mut seen_ids: HashSet<&str> = HashSet::new();
    let mut seen_outputs: HashMap<String, &str> = HashMap::new();
    let mut targets = Vec::new();

    for raw in &file.targets {
        let id = raw.id.as_str();
        if !is_valid_id(id) {
            problems.push(schema(format!("target id `{id}` must match ^[a-z0-9-]+$")));
            continue;
        }
        if !seen_ids.insert(id) {
            problems.push(Diagnostic::new(
                codes::E_TARGET_CONFLICT,
                format!("duplicate target id `{id}`"),
            ));
            continue;
        }
        if raw.enabled == Some(false) {
            continue;
        }

        let Some(root) = normalize_relative(&raw.root).filter(|_| !raw.root.is_empty()) else {
            problems.push(schema(format!(
                "target `{id}`: root must be a non-empty relative path inside the workspace, got \"{}\"",
                raw.root
            )));
            continue;
        };

        let output = match &raw.output {
            None => format!("dist/{id}/{id}.pdf"),
            Some(value) => match check_output(id, value) {
                Ok(output) => output,
                Err(d) => {
                    problems.push(d);
                    continue;
                }
            },
        };
        if let Some(previous) = seen_outputs.insert(output.clone(), id) {
            problems.push(Diagnostic::new(
                codes::E_TARGET_CONFLICT,
                format!("targets `{id}` and `{previous}` both write `{output}`"),
            ));
            continue;
        }

        targets.push(TargetDef {
            id: id.to_owned(),
            root: PathBuf::from(root),
            profile: raw.profile.clone(),
            output: PathBuf::from(output),
        });
    }

    if problems.has_errors() {
        return Err(problems);
    }
    Ok(TargetDefs {
        default_profile: file.defaults.and_then(|d| d.profile),
        targets,
    })
}

#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "names are matched exactly as the build tools write them; case-folding would change behaviour"
)]
fn check_output(id: &str, value: &str) -> Result<String, Diagnostic> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(schema(format!("target `{id}`: output must not be empty")));
    }
    let slashed = trimmed.replace('\\', "/");
    if slashed.split('/').any(|part| part == "..") {
        return Err(schema(format!(
            "target `{id}`: output must not contain `..`, got \"{value}\""
        )));
    }
    let Some(normalized) = normalize_relative(trimmed) else {
        return Err(schema(format!(
            "target `{id}`: output must be relative to the workspace, got \"{value}\""
        )));
    };
    if !normalized.ends_with(".pdf") {
        return Err(schema(format!(
            "target `{id}`: output must end with .pdf, got \"{value}\""
        )));
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(text: &str) -> Result<TargetDefs, Diagnostics> {
        parse(Path::new("build-targets.toml"), text)
    }

    fn codes_of(err: &Diagnostics) -> Vec<&'static str> {
        err.iter().map(|d| d.code).collect()
    }

    #[test]
    fn minimal_file_uses_the_default_output() {
        let defs = parse_str("[[targets]]\nid = \"spec\"\nroot = \"docs\"\n").unwrap();
        assert_eq!(defs.targets.len(), 1);
        assert_eq!(defs.targets[0].output, PathBuf::from("dist/spec/spec.pdf"));
        assert_eq!(defs.targets[0].root, PathBuf::from("docs"));
        assert_eq!(defs.default_profile, None);
    }

    #[test]
    fn explicit_output_is_normalized() {
        let defs =
            parse_str("[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \" out\\\\sub/./a.pdf \"\n")
                .unwrap();
        assert_eq!(defs.targets[0].output, PathBuf::from("out/sub/a.pdf"));
    }

    #[test]
    fn disabled_targets_are_dropped_but_their_ids_still_count() {
        let defs = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\nenabled = false\n",
        )
        .unwrap();
        assert_eq!(defs.targets.len(), 1);
        let err = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\nenabled = false\n[[targets]]\nid = \"a\"\nroot = \"b\"\n",
        )
        .unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_TARGET_CONFLICT]);
    }

    #[test]
    fn disabled_target_output_is_not_checked_or_compared() {
        let defs = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \"x.pdf\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\noutput = \"x.pdf\"\nenabled = false\n[[targets]]\nid = \"c\"\nroot = \"c\"\noutput = \"/bad\"\nenabled = false\n",
        )
        .unwrap();
        assert_eq!(defs.targets.len(), 1);
    }

    #[test]
    fn duplicate_ids_conflict() {
        let err = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n[[targets]]\nid = \"a\"\nroot = \"b\"\n",
        )
        .unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_TARGET_CONFLICT]);
    }

    #[test]
    fn duplicate_outputs_conflict_even_when_spelled_differently() {
        let err = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \"o/x.pdf\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\noutput = \"./o//x.pdf\"\n",
        )
        .unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_TARGET_CONFLICT]);
        // A default output collides with an explicit one too.
        let err = parse_str(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\noutput = \"dist/a/a.pdf\"\n",
        )
        .unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_TARGET_CONFLICT]);
    }

    #[test]
    fn output_rules() {
        for (output, ok) in [
            ("x.pdf", true),
            ("a/b/c.pdf", true),
            ("x.html", false),
            ("x", false),
            ("", false),
            ("  ", false),
            ("/abs/x.pdf", false),
            ("C:/x.pdf", false),
            ("..\\x.pdf", false),
            ("a/../x.pdf", false),
        ] {
            let text = format!("[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = '{output}'\n");
            let result = parse_str(&text);
            assert_eq!(result.is_ok(), ok, "{output:?}");
            if let Err(err) = result {
                assert_eq!(codes_of(&err), [codes::E_CONFIG_SCHEMA], "{output:?}");
            }
        }
    }

    #[test]
    fn id_rules() {
        for (id, ok) in [
            ("a-1", true),
            ("A", false),
            ("a_b", false),
            ("a b", false),
            ("", false),
        ] {
            let text = format!("[[targets]]\nid = \"{id}\"\nroot = \"a\"\n");
            assert_eq!(parse_str(&text).is_ok(), ok, "{id:?}");
        }
    }

    #[test]
    fn root_must_stay_inside_the_workspace() {
        for root in ["", "/abs", "../up", "a/../../b"] {
            let text = format!("[[targets]]\nid = \"a\"\nroot = \"{root}\"\n");
            assert!(parse_str(&text).is_err(), "{root:?}");
        }
        let defs = parse_str("[[targets]]\nid = \"a\"\nroot = \"./docs/\"\n").unwrap();
        assert_eq!(defs.targets[0].root, PathBuf::from("docs"));
    }

    #[test]
    fn no_targets_and_unknown_keys_are_schema_errors() {
        assert_eq!(
            codes_of(&parse_str("").unwrap_err()),
            [codes::E_CONFIG_SCHEMA]
        );
        let err = parse_str("[[targets]]\nid = \"a\"\nroot = \"a\"\ncolor = 1\n").unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_CONFIG_SCHEMA]);
        let err = parse_str("extra = 1\n[[targets]]\nid = \"a\"\nroot = \"a\"\n").unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_CONFIG_SCHEMA]);
    }

    #[test]
    fn syntax_errors_carry_a_position() {
        let err = parse_str("[[targets]\nid = \"a\"\n").unwrap_err();
        let d = err.iter().next().unwrap();
        // Position comes from the TOML error; the code is the schema code only for
        // well-formed TOML.
        assert_eq!(d.code, codes::E_CONFIG_PARSE);
        assert_eq!(d.span.as_ref().map(|s| s.line), Some(1));
    }

    #[test]
    fn defaults_profile_is_read() {
        let defs = parse_str(
            "[defaults]\nprofile = \"config/p.toml\"\n[[targets]]\nid = \"a\"\nroot = \"a\"\n",
        )
        .unwrap();
        assert_eq!(defs.default_profile.as_deref(), Some("config/p.toml"));
    }
}
