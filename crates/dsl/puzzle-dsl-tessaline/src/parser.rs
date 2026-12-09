// Ported from sotola122/Tessaline src/parser.ts (MIT, Copyright sotola122)
//
//! YAML and JSON spec loading.
//!
//! The original uses the `yaml` package (YAML 1.2, core schema, duplicate keys
//! rejected, merge keys off). `serde-saphyr` is configured the same way: only
//! `true`/`false` spellings are booleans, `<<` is an ordinary key, duplicate
//! keys are an error. JSON is read by the same parser because it is YAML.

use serde_saphyr::{DuplicateKeyPolicy, MergeKeyPolicy, NonFiniteFloatPolicy, Options};

use crate::value::Value;

/// A spec that could not be read: a syntax error or a root that is not a mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    /// 1-based position in the source, when the YAML parser reports one.
    pub line: Option<u32>,
    pub column: Option<u32>,
}

fn options() -> Options {
    let mut options = Options::default();
    options.duplicate_keys = DuplicateKeyPolicy::Error;
    options.merge_keys = MergeKeyPolicy::AsOrdinary;
    options.strict_booleans = true;
    options.with_snippet = false;
    // `.inf` and `.nan` are numbers in the core schema.
    options.non_finite_float_policy = NonFiniteFloatPolicy::PassThrough;
    options
}

fn read(source: &str) -> Result<Value, ParseError> {
    serde_saphyr::from_str_with_options::<Value>(source, options()).map_err(|error| {
        let location = error.location();
        ParseError {
            message: error.to_string(),
            line: location.and_then(|l| u32::try_from(l.line()).ok()),
            column: location.and_then(|l| u32::try_from(l.column()).ok()),
        }
    })
}

fn require_mapping(value: Value, message: String) -> Result<Value, ParseError> {
    if value.is_record() {
        Ok(value)
    } else {
        Err(ParseError {
            message,
            line: None,
            column: None,
        })
    }
}

/// `parseSpec`: the spec as a mapping. `source_name` labels the error.
pub fn parse_spec(source: &str, source_name: &str) -> Result<Value, ParseError> {
    require_mapping(
        read(source)?,
        format!("{source_name}: YAML root must be an object."),
    )
}

/// `parseJsonOrYamlObject`: a mapping, for the `apidoc` fence description.
pub fn parse_json_or_yaml_object(source: &str, source_name: &str) -> Result<Value, ParseError> {
    require_mapping(
        read(source)?,
        format!("{source_name}: block must be a mapping object."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_read_as_yaml() {
        let value =
            parse_spec(r#"{"apiVersion": "interface-spec/v1", "n": [1, 2.5]}"#, "x").unwrap();
        assert_eq!(
            value.get("apiVersion").and_then(Value::as_str),
            Some("interface-spec/v1")
        );
    }

    #[test]
    fn the_root_must_be_a_mapping() {
        for source in ["", "- a\n- b", "plain", "null"] {
            let error = parse_spec(source, "<inline>").unwrap_err();
            assert_eq!(error.message, "<inline>: YAML root must be an object.");
        }
        let error = parse_json_or_yaml_object("[1]", "block").unwrap_err();
        assert_eq!(error.message, "block: block must be a mapping object.");
    }

    #[test]
    fn core_schema_scalars() {
        let value = parse_spec(
            "a: yes\nb: true\nc: 0x1F\nd: 0o17\ne: 1.0\nf: 2026-12-06\ng: ~\nh: .inf\ni: 0.1.0\nj: 0755\n<<: 1",
            "x",
        )
        .unwrap();
        assert_eq!(value.get("a"), Some(&Value::Str("yes".into())));
        assert_eq!(value.get("b"), Some(&Value::Bool(true)));
        assert_eq!(value.get("c"), Some(&Value::Num(31.0)));
        assert_eq!(value.get("d"), Some(&Value::Num(15.0)));
        assert_eq!(value.get("e"), Some(&Value::Num(1.0)));
        assert_eq!(value.get("f"), Some(&Value::Str("2026-12-06".into())));
        assert_eq!(value.get("g"), Some(&Value::Null));
        assert_eq!(value.get("h"), Some(&Value::Num(f64::INFINITY)));
        assert_eq!(value.get("i"), Some(&Value::Str("0.1.0".into())));
        assert_eq!(value.get("j"), Some(&Value::Num(755.0)));
        assert_eq!(value.get("<<"), Some(&Value::Num(1.0)));
    }

    #[test]
    fn a_syntax_error_has_a_position() {
        let error = parse_spec("a: [1, 2\nb: 3", "x").unwrap_err();
        assert!(error.line.is_some());
    }

    #[test]
    fn duplicate_keys_are_rejected() {
        assert!(parse_spec("a: 1\na: 2", "x").is_err());
    }
}
