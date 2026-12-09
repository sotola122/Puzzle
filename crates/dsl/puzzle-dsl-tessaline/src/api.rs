// Ported from sotola122/Tessaline src/index.ts (MIT, Copyright sotola122)
//
//! The library-level entry points: parse, validate, filter, normalise and
//! render a spec given as text. They behave as the TypeScript library does;
//! the goldens were compared against them. [`crate::render`] is the thin layer
//! Puzzle calls.

use puzzle_diag::{Diagnostic, Diagnostics};
use puzzle_dsl_core::{diagnostic, diagnostic_at};

use crate::codes;
use crate::html::render_spec_fragment;
use crate::model::NormalizedSpec;
use crate::normalize::{filter_operations, normalize_spec};
use crate::options::RenderOptions;
use crate::parser::{ParseError, parse_spec};
use crate::svg::render_spec_svg;
use crate::tables::{SELECTORS, is_known_selector};
use crate::validate::{Issue, Severity, validate_spec};
use crate::value::Value;

/// `InterfaceParseResult`: the spec and the findings of validation (errors
/// and warnings). A spec with errors is still returned.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseResult {
    pub spec: Value,
    pub diagnostics: Diagnostics,
}

/// `InterfaceHtmlResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct HtmlResult {
    pub html: String,
    pub operation_ids: Vec<String>,
    pub section_ids: Vec<String>,
    pub source_paths: Vec<String>,
    /// The validation warnings, or `IF_E_EMPTY_FILTER`.
    pub diagnostics: Diagnostics,
}

/// `InterfaceSvgRenderResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgRenderResult {
    pub svg: String,
    pub width: f64,
    pub height: f64,
    pub operation_ids: Vec<String>,
    pub section_ids: Vec<String>,
    pub source_paths: Vec<String>,
    pub diagnostics: Diagnostics,
}

/// Why a render failed: the diagnostics the library reports, and the
/// validation warnings found before it failed (Puzzle reports both).
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub diagnostics: Diagnostics,
    pub warnings: Diagnostics,
}

impl Failure {
    fn of(diagnostic: Diagnostic) -> Self {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(diagnostic);
        Self {
            diagnostics,
            warnings: Diagnostics::new(),
        }
    }

    /// The library's diagnostics followed by the warnings.
    pub fn into_all(mut self) -> Diagnostics {
        self.diagnostics.extend(self.warnings);
        self.diagnostics
    }
}

fn parse_failure(error: ParseError) -> Diagnostic {
    match (error.line, error.column) {
        (Some(line), column) => {
            diagnostic_at(codes::IF_E_PARSE, error.message, line, column.unwrap_or(1))
        }
        _ => diagnostic(codes::IF_E_PARSE, error.message),
    }
}

fn from_issue(issue: &Issue) -> Diagnostic {
    let code = match issue.severity {
        Severity::Error => codes::IF_E_VALIDATE,
        Severity::Warning => codes::IF_W_VALIDATE,
    };
    diagnostic(code, issue.message.clone()).with_hint(issue.path.clone())
}

/// `parseInterfaceSpec`. `source_name` labels a root that is not a mapping.
pub fn parse_interface_spec(
    source: &str,
    source_name: Option<&str>,
) -> Result<ParseResult, Diagnostics> {
    let name = source_name.unwrap_or("<inline>");
    let spec = parse_spec(source, name).map_err(|error| {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(parse_failure(error));
        diagnostics
    })?;
    let mut diagnostics = Diagnostics::new();
    for issue in validate_spec(&spec) {
        diagnostics.push(from_issue(&issue));
    }
    Ok(ParseResult { spec, diagnostics })
}

/// The spec, ready to filter, and its validation warnings.
struct Compiled {
    spec: Value,
    warnings: Diagnostics,
}

/// `compileFiltered` up to the filter: parse, check the table selectors, fail
/// on validation errors.
fn compile(source: &str, options: &RenderOptions) -> Result<Compiled, Failure> {
    let parsed = parse_interface_spec(source, None).map_err(|diagnostics| Failure {
        diagnostics,
        warnings: Diagnostics::new(),
    })?;
    let (errors, warnings): (Vec<_>, Vec<_>) = parsed
        .diagnostics
        .iter()
        .cloned()
        .partition(|d| d.severity == puzzle_diag::Severity::Error);
    let warnings: Diagnostics = warnings.into_iter().collect();
    if !errors.is_empty() {
        return Err(Failure {
            diagnostics: errors.into_iter().collect(),
            warnings,
        });
    }
    let unknown = unknown_selectors(options);
    if !unknown.is_empty() {
        return Err(Failure {
            diagnostics: unknown,
            warnings,
        });
    }
    Ok(Compiled {
        spec: parsed.spec,
        warnings,
    })
}

fn unknown_selectors(options: &RenderOptions) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    for selector in options.tables.iter().flatten() {
        if !is_known_selector(selector) {
            diagnostics.push(diagnostic(
                codes::IF_E_UNKNOWN_TABLE,
                format!(
                    "unknown table id \"{selector}\" in include.tables; the ids are {}",
                    SELECTORS.join(", ")
                ),
            ));
        }
    }
    diagnostics
}

fn empty_filter() -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    diagnostics.push(diagnostic(
        codes::IF_E_EMPTY_FILTER,
        "No operations matched the current filter",
    ));
    diagnostics
}

/// `sectionIdsFrom`: operation ids and the titles of the generic, parameter and message tables.
fn section_ids(normalized: &NormalizedSpec) -> Vec<String> {
    normalized
        .operations
        .iter()
        .flat_map(|operation| {
            std::iter::once(operation.id.clone())
                .chain(operation.generic_tables.iter().map(|t| t.title.clone()))
                .chain(operation.parameter_tables.iter().map(|t| t.title.clone()))
                .chain(operation.message_tables.iter().map(|t| t.title.clone()))
        })
        .collect()
}

fn source_paths(options: &RenderOptions) -> Vec<String> {
    options.source_path.iter().cloned().collect()
}

/// `renderInterfaceHTML`, with the failure split Puzzle needs.
pub fn render_interface_html_checked(
    source: &str,
    options: &RenderOptions,
) -> Result<HtmlResult, Failure> {
    let compiled = compile(source, options)?;
    let operations = filter_operations(&compiled.spec, &options.filter());
    if operations.is_empty() {
        return Ok(HtmlResult {
            html: String::new(),
            operation_ids: Vec::new(),
            section_ids: Vec::new(),
            source_paths: source_paths(options),
            diagnostics: empty_filter(),
        });
    }
    let normalized = normalize_spec(&compiled.spec, &operations);
    Ok(HtmlResult {
        html: render_spec_fragment(&normalized, options),
        operation_ids: normalized.operations.iter().map(|o| o.id.clone()).collect(),
        section_ids: section_ids(&normalized),
        source_paths: source_paths(options),
        diagnostics: compiled.warnings,
    })
}

/// `renderInterfaceHTML`.
pub fn render_interface_html(
    source: &str,
    options: &RenderOptions,
) -> Result<HtmlResult, Diagnostics> {
    render_interface_html_checked(source, options).map_err(|failure| failure.diagnostics)
}

/// `renderInterfaceSVG`, with the failure split Puzzle needs.
pub fn render_interface_svg_checked(
    source: &str,
    options: &RenderOptions,
) -> Result<SvgRenderResult, Failure> {
    let compiled = compile(source, options)?;
    let operations = filter_operations(&compiled.spec, &options.filter());
    if operations.is_empty() {
        return Ok(SvgRenderResult {
            svg: String::new(),
            width: 0.0,
            height: 0.0,
            operation_ids: Vec::new(),
            section_ids: Vec::new(),
            source_paths: source_paths(options),
            diagnostics: empty_filter(),
        });
    }
    if operations.len() > 1 {
        let mut failure = Failure::of(diagnostic(
            codes::IF_E_SVG_MULTI_OP,
            MULTI_OPERATION_MESSAGE,
        ));
        failure.warnings = compiled.warnings;
        return Err(failure);
    }
    let normalized = normalize_spec(&compiled.spec, &operations);
    let rendered = render_spec_svg(&normalized, options);
    Ok(SvgRenderResult {
        svg: rendered.svg,
        width: rendered.width,
        height: rendered.height,
        operation_ids: normalized.operations.iter().map(|o| o.id.clone()).collect(),
        section_ids: section_ids(&normalized),
        source_paths: source_paths(options),
        diagnostics: compiled.warnings,
    })
}

/// `renderInterfaceSVG`.
pub fn render_interface_svg(
    source: &str,
    options: &RenderOptions,
) -> Result<SvgRenderResult, Diagnostics> {
    render_interface_svg_checked(source, options).map_err(|failure| failure.diagnostics)
}

const MULTI_OPERATION_MESSAGE: &str = "SVG output is limited to a single operation. Use renderer: html for the full spec, or set operation: <id> to export one operation as SVG.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Include;
    use puzzle_diag::Severity as DiagSeverity;

    const SPEC: &str = "apiVersion: interface-spec/v1
info:
  id: sample
  title: Sample
  version: 0.1.0
operations:
  - id: getItem
    title: Get item
    interfaceType: api
    transport: http
    pattern: requestResponse
    address:
      kind: path
      method: GET
      value: /items/{id}
    parameters:
      path:
        id:
          type: string
          required: true
          description: Item identifier
";

    const TWO: &str = "  - id: listItems
    title: List items
    interfaceType: api
    transport: http
    pattern: requestResponse
    address:
      kind: path
      method: GET
      value: /items
";

    #[test]
    fn a_valid_spec_parses_without_findings() {
        let parsed = parse_interface_spec(SPEC, None).unwrap();
        assert!(parsed.diagnostics.is_empty());
        assert_eq!(
            parsed.spec.get("apiVersion").and_then(Value::as_str),
            Some("interface-spec/v1")
        );
    }

    #[test]
    fn html_reports_metadata_and_ids() {
        let options = RenderOptions {
            source_path: Some("spec.yml".into()),
            ..RenderOptions::default()
        };
        let result = render_interface_html(SPEC, &options).unwrap();
        assert!(result.html.contains("Get item"));
        assert_eq!(result.operation_ids, ["getItem"]);
        assert_eq!(result.section_ids, ["getItem", "Path Parameters"]);
        assert_eq!(result.source_paths, ["spec.yml"]);
        assert!(!result.html.contains("<script"));
    }

    #[test]
    fn an_empty_filter_is_a_diagnostic_not_an_error() {
        let options = RenderOptions {
            operation: Some("missing".into()),
            ..RenderOptions::default()
        };
        let result = render_interface_html(SPEC, &options).unwrap();
        assert_eq!(result.html, "");
        let codes: Vec<_> = result.diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes, ["IF_E_EMPTY_FILTER"]);
    }

    #[test]
    fn anchors_carry_the_id_prefix() {
        let options = RenderOptions {
            id_prefix: "doc-".into(),
            ..RenderOptions::default()
        };
        let html = render_interface_html(SPEC, &options).unwrap().html;
        assert!(html.contains("href=\"#doc-if-op-getitem\""));
        assert!(html.contains("id=\"doc-if-op-getitem\""));
        assert!(!html.contains("href=\"#getItem\""));
    }

    #[test]
    fn svg_is_limited_to_one_operation() {
        let multi = format!("{SPEC}{TWO}");
        let diagnostics = render_interface_svg(&multi, &RenderOptions::default()).unwrap_err();
        let first = diagnostics.iter().next().unwrap();
        assert_eq!(first.code, "IF_E_SVG_MULTI_OP");
        assert_eq!(first.message, MULTI_OPERATION_MESSAGE);
        let one = render_interface_svg(
            &multi,
            &RenderOptions {
                operation: Some("getItem".into()),
                ..RenderOptions::default()
            },
        )
        .unwrap();
        assert_eq!(one.operation_ids, ["getItem"]);
        assert!(one.svg.contains("Get item"));
        assert_eq!(one.svg.matches("<svg").count(), 1);
        assert!(!one.svg.contains("foreignObject"));
    }

    #[test]
    fn validation_errors_stop_the_render_and_warnings_ride_along() {
        let broken = SPEC.replace("id: sample", "id: ''");
        let failure =
            render_interface_html_checked(&broken, &RenderOptions::default()).unwrap_err();
        let first = failure.diagnostics.iter().next().unwrap();
        assert_eq!(first.code, "IF_E_VALIDATE");
        assert_eq!(first.message, "must be a non-empty string.");
        assert_eq!(first.hint.as_deref(), Some("info.id"));
        assert_eq!(first.severity, DiagSeverity::Error);

        // An address placeholder outside http/mqtt is a warning, not an error.
        let warned = SPEC
            .replace("transport: http", "transport: grpc")
            .replace("kind: path", "kind: serviceMethod")
            .replace("/items/{id}", "/items/{other}");
        let result = render_interface_html(&warned, &RenderOptions::default()).unwrap();
        let warning = result.diagnostics.iter().next().unwrap();
        assert_eq!(warning.code, "IF_W_VALIDATE");
        assert_eq!(warning.severity, DiagSeverity::Warning);
        assert_eq!(
            warning.message,
            "address parameter \"other\" is used in address.value but not defined in parameters."
        );
        // The warning is not an error for the library, so `into_all` only matters on failure.
        let both = SPEC
            .replace("id: sample", "id: ''")
            .replace("kind: path", "kind: x")
            .replace("/items/{id}", "/items/{other}");
        let failure = render_interface_html_checked(&both, &RenderOptions::default()).unwrap_err();
        assert_eq!(failure.warnings.iter().count(), 1);
        assert_eq!(failure.into_all().iter().count(), 2);
    }

    #[test]
    fn a_syntax_error_is_if_e_parse() {
        let diagnostics = parse_interface_spec("a: [1,", Some("spec.yml")).unwrap_err();
        let first = diagnostics.iter().next().unwrap();
        assert_eq!(first.code, "IF_E_PARSE");
        let diagnostics = parse_interface_spec("- a", Some("spec.yml")).unwrap_err();
        assert_eq!(
            diagnostics.iter().next().unwrap().message,
            "spec.yml: YAML root must be an object."
        );
    }

    #[test]
    fn unknown_table_ids_are_rejected() {
        let options = RenderOptions {
            tables: Some(vec!["address".into(), "nope".into()]),
            ..RenderOptions::default()
        };
        let diagnostics = render_interface_html(SPEC, &options).unwrap_err();
        let first = diagnostics.iter().next().unwrap();
        assert_eq!(first.code, "IF_E_UNKNOWN_TABLE");
        assert!(first.message.starts_with("unknown table id \"nope\""));
    }

    #[test]
    fn the_renderer_filter_is_stricter_than_the_normaliser_one() {
        let two = format!("{SPEC}{TWO}").replace("requestResponse\n    address:\n      kind: path\n      method: GET\n      value: /items\n", "requestResponse\n    tags: [x]\n    address:\n      kind: path\n      method: GET\n      value: /items\n");
        let by_tags = RenderOptions {
            include: Include {
                tags: Some(vec!["x".into(), "y".into()]),
                ..Include::default()
            },
            ..RenderOptions::default()
        };
        // `x` passes the "any tag" filter, but the renderer wants every tag.
        let result = render_interface_html(&two, &by_tags).unwrap();
        assert_eq!(result.operation_ids, ["listItems"]);
        assert!(!result.html.contains("if-op-listitems\""));
        let none = RenderOptions {
            include_operations: Some(Vec::new()),
            ..RenderOptions::default()
        };
        // An empty list keeps everything in the normaliser and nothing in the renderer.
        let result = render_interface_html(SPEC, &none).unwrap();
        assert!(
            result
                .html
                .contains("No operations matched the current filter.")
        );
    }
}
