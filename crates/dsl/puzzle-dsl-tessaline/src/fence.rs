//! The `apidoc` fence: Puzzle's entry into the library.
//!
//! The fence description is YAML or JSON:
//!
//! ```yaml
//! source: specs/device.yml    # required, relative to <root>/src
//! renderer: html              # html | svg, optional
//! operation: getItem          # optional
//! include:                    # optional
//!   transport: http
//!   interfaceType: api
//!   pattern: requestResponse
//!   tags: [device]
//!   tables: [address, parameters, errors]   # Puzzle: tables to draw, in order
//! ```
//!
//! The renderer is a pure function of the description and the contents of the
//! file `source` names (`Request::files`).

use puzzle_diag::{Diagnostics, codes as diag_codes};
use puzzle_dsl_core::{Rendered, Request, Svg, Want, diagnostic, diagnostic_at, render_failure};

use crate::api::{render_interface_html_checked, render_interface_svg_checked};
use crate::html_shared::Chrome;
use crate::model::Include;
use crate::options::RenderOptions;
use crate::parser::parse_json_or_yaml_object;
use crate::svg::{SvgStyle, Wrap};
use crate::value::Value;

/// CSS pixels per millimetre (1 px = 1/96 inch).
const PX_PER_MM: f64 = 96.0 / 25.4;

/// The output an `apidoc` description asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Renderer {
    Html,
    Svg,
}

/// A parsed `apidoc` description.
#[derive(Debug, Clone, PartialEq)]
struct Config {
    /// Path of the spec, trimmed.
    source: String,
    renderer: Option<Renderer>,
    operation: Option<String>,
    include: Include,
    tables: Option<Vec<String>>,
}

fn error(message: impl std::fmt::Display) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    diagnostics.push(render_failure(format!("apidoc block: {message}")));
    diagnostics
}

fn optional_string(include: &Value, key: &str) -> Result<Option<String>, Diagnostics> {
    match include.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Str(text)) => Ok(Some(text.clone())),
        Some(_) => Err(error(format!("include.{key} must be a string."))),
    }
}

fn string_list(include: &Value, key: &str) -> Result<Option<Vec<String>>, Diagnostics> {
    match include.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Seq(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(|| error(format!("include.{key} must be an array of strings."))),
        Some(_) => Err(error(format!("include.{key} must be an array of strings."))),
    }
}

fn parse_config(description: &str) -> Result<Config, Diagnostics> {
    let config = parse_json_or_yaml_object(description, "apidoc block").map_err(|failure| {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(match failure.line {
            Some(line) => diagnostic_at(
                diag_codes::E_DSL_RENDER,
                failure.message,
                line,
                failure.column.unwrap_or(1),
            ),
            None => diagnostic(diag_codes::E_DSL_RENDER, failure.message),
        });
        diagnostics
    })?;

    let source = match config.get("source") {
        Some(Value::Str(text)) if !crate::value::js_trim(text).is_empty() => {
            crate::value::js_trim(text).to_owned()
        }
        _ => {
            return Err(error(
                "source is required and must be a non-empty string.".to_owned(),
            ));
        }
    };
    let renderer = match config.get("renderer") {
        None | Some(Value::Null) => None,
        Some(Value::Str(text)) if text == "html" => Some(Renderer::Html),
        Some(Value::Str(text)) if text == "svg" => Some(Renderer::Svg),
        Some(_) => {
            return Err(error(
                "renderer must be \"html\" or \"svg\" when set.".to_owned(),
            ));
        }
    };
    let operation = config
        .get("operation")
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut include = Include::default();
    let mut tables = None;
    match config.get("include") {
        None | Some(Value::Null) => {}
        Some(block @ Value::Map(_)) => {
            include.transport = optional_string(block, "transport")?;
            include.interface_type = optional_string(block, "interfaceType")?;
            include.pattern = optional_string(block, "pattern")?;
            include.tags = string_list(block, "tags")?;
            tables = string_list(block, "tables")?;
        }
        Some(_) => return Err(error("include must be a mapping.".to_owned())),
    }
    Ok(Config {
        source,
        renderer,
        operation,
        include,
        tables,
    })
}

/// The spec files the description reads: its `source`, if it names one. A
/// description that cannot be read has none; [`render`] reports why.
pub fn references(description: &str) -> Vec<String> {
    parse_json_or_yaml_object(description, "apidoc block")
        .ok()
        .and_then(|config| match config.get("source") {
            Some(Value::Str(text)) => Some(crate::value::js_trim(text).to_owned()),
            _ => None,
        })
        .filter(|path| !path.is_empty())
        .into_iter()
        .collect()
}

/// Renders one `apidoc` description.
///
/// - `renderer: svg` gives one SVG; otherwise `request.want` decides: HTML for
///   [`Want::Html`], one SVG for [`Want::Svg`].
/// - The document title, the description and the table headings are not drawn
///   (the Markdown carries them). `include.tables` selects the tables.
/// - The SVG is as wide as the body (`options.packet.body_width_mm`) so its text
///   is printed at its natural size, wraps by measured width, and uses the
///   palette and the body font stack.
/// - Validation warnings are returned in [`Rendered::warnings`]; errors, an
///   empty filter and an operation count that does not fit an SVG are `Err`.
pub fn render(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let config = parse_config(request.source)?;
    let Some(spec) = request.file(&config.source) else {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(diagnostic(
            diag_codes::E_DSL_FILE_NOT_FOUND,
            format!("apidoc block: source file not found: {}", config.source),
        ));
        return Err(diagnostics);
    };

    let palette = &request.options.palette;
    let options = RenderOptions {
        id_prefix: request.id_prefix.to_owned(),
        operation: config.operation.clone(),
        include_operations: None,
        include: config.include.clone(),
        source_path: Some(config.source.clone()),
        tables: config.tables.clone(),
        chrome: Chrome::Bare,
        svg: SvgStyle {
            page_width: request.options.packet.body_width_mm * PX_PER_MM,
            wrap: Wrap::Measured,
            colors: palette.tessaline_colors(),
            font_family: request.options.fonts.body_stack(),
        },
    };

    let as_html = config.renderer != Some(Renderer::Svg) && request.want == Want::Html;
    if as_html {
        let result =
            render_interface_html_checked(spec, &options).map_err(super::api::Failure::into_all)?;
        return finish(result.diagnostics, |warnings| Rendered {
            output: puzzle_dsl_core::Output::Html(result.html),
            warnings,
        });
    }
    let result =
        render_interface_svg_checked(spec, &options).map_err(super::api::Failure::into_all)?;
    let svg = Svg::from_xml(result.svg, "")
        .ok_or_else(|| error("the SVG has no usable size.".to_owned()))?;
    finish(result.diagnostics, |warnings| Rendered {
        output: puzzle_dsl_core::Output::Svg(vec![svg]),
        warnings,
    })
}

/// Errors among the result's diagnostics (`IF_E_EMPTY_FILTER`) fail the
/// render; warnings go with the output.
fn finish(
    diagnostics: Diagnostics,
    build: impl FnOnce(Diagnostics) -> Rendered,
) -> Result<Rendered, Diagnostics> {
    if diagnostics.has_errors() {
        Err(diagnostics)
    } else {
        Ok(build(diagnostics))
    }
}
