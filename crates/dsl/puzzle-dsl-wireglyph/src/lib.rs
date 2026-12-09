// Ported from Wireglyph (not publicly available) src/index.ts, src/errors.ts (MIT, Copyright (c) sotola122)
//! Port of Wireglyph 0.1.2: packet layouts, register maps and memory maps as SVG,
//! and the DIP switch tables of Wireglyph 3.1.1.
//!
//! Four descriptions are supported, each a small line-based language:
//!
//! - **packet**: `title:`, `cols:`, then fields `B1-2: Label = value @preset role=role`
//!   with optional bit tables (`bits:`) that hang below the field;
//! - **register map**: `register`, `width:`, then `[15:8] NAME` bit fields,
//!   most significant bit leftmost;
//! - **memory map**: `memorymap`, then `[0x0-0xfff] NAME` regions on a
//!   vertical address axis;
//! - **DIP switch**: `dipsw`, `width:`, `switch:`, then `0b<pattern> <meaning>`
//!   rows drawn as a table with a cell per switch (ON, OFF or don't-care).
//!
//! # Entry points
//!
//! [`render_packet`], [`render_register_map`], [`render_memory_map`] and
//! [`render_dipsw`] are the functions `puzzle-dsl` calls. They draw with the palette, fonts and
//! page size of the [`Request`], without the title and description bands of
//! the original (the `title:` goes to [`Svg::alt`](puzzle_dsl_core::Svg), where
//! it becomes the figure caption), and return one SVG per page.
//!
//! The functions with a [`RenderOptions`] ([`render_packet_svg`],
//! [`render_packet_svg_pages`], [`render_register_map_svg`],
//! [`render_memory_map_svg`], [`render_wireglyph_svg`], and the stages in
//! [`parser`], [`validate`], [`normalize`], [`layout`] and [`render`]) behave
//! like the TypeScript library, bands and grey palette included, and are what
//! the TS comparison ran against.

use std::borrow::Cow;

use puzzle_diag::{Diagnostics, Severity};
use puzzle_dsl_core::{Output, Rendered, Request, Svg, render_failure};

pub mod ast;
pub mod detect;
pub mod diagnostics;
mod js;
pub mod layout;
pub mod model;
pub mod normalize;
pub mod parser;
pub mod render;
pub mod validate;

pub use ast::{
    ByteRange, PacketBitAst, PacketDslAst, PacketDslDiagnostic, PacketFieldAst, SourcePosition,
    Wrap,
};
pub use detect::{WireglyphKind, detect_wireglyph_kind};
pub use diagnostics::{WireglyphError, codes, to_diagnostic, to_diagnostics};
pub use layout::text::{fit_then_wrap, measure_text_width, wrap_packet_text};
pub use layout::theme::{FontSizeOverrides, RenderOptions};
pub use model::NormalizedPacketDiagram;
pub use parser::dipsw::{DipswCellState, DipswParseResult, DipswRow, parse_dipsw_dsl};
pub use parser::memorymap::{MemoryMapParseResult, MemoryMapRegion, parse_memory_map_dsl};
pub use parser::packet::parse_packet_dsl;
pub use parser::register::{RegisterMapParseResult, parse_register_map_dsl};
pub use render::packet_svg::RenderedSvgPage;
pub use validate::validate_packet_ast;

use normalize::diagram::adapt_to_normalized_packet_diagram;
use normalize::packet::normalize_packet;
use render::dipsw_svg::render_dipsw_from_parse;
use render::memorymap_svg::render_memory_map_from_parse;
use render::packet_svg::render_packet_pages;

/// A packet that passed every stage up to the diagram, and its warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledPacket {
    pub diagram: NormalizedPacketDiagram,
    /// Warnings of the validator and normaliser, in order.
    pub warnings: Vec<PacketDslDiagnostic>,
}

fn has_errors(findings: &[PacketDslDiagnostic]) -> bool {
    findings.iter().any(PacketDslDiagnostic::is_error)
}

/// Validate, normalise and adapt a parsed AST (`compileAst` / the second half of
/// `compilePacket`). `findings` are the diagnostics of the earlier stages; they
/// come first in the result.
fn compile_parsed(
    ast: &PacketDslAst,
    mut findings: Vec<PacketDslDiagnostic>,
) -> Result<CompiledPacket, Diagnostics> {
    findings.extend(validate_packet_ast(ast));
    if has_errors(&findings) {
        return Err(to_diagnostics(&findings));
    }
    let normalized = normalize_packet(ast, &mut findings);
    if has_errors(&findings) {
        return Err(to_diagnostics(&findings));
    }
    let diagram = adapt_to_normalized_packet_diagram(&normalized).map_err(Diagnostics::from)?;
    Ok(CompiledPacket {
        diagram,
        warnings: findings,
    })
}

/// `compilePacket`: parse, validate, normalise and adapt a packet description.
/// `line_offset` is the 1-based line of its first line.
pub fn compile_packet(
    source: &str,
    block_index: u32,
    line_offset: u32,
) -> Result<CompiledPacket, Diagnostics> {
    let mut parse = Vec::new();
    let ast = parse_packet_dsl(source, block_index, line_offset, &mut parse);
    if has_errors(&parse) {
        return Err(to_diagnostics(&parse));
    }
    compile_parsed(&ast, parse)
}

/// The stages of a packet as the golden export records them
/// (`ast.json`, `diagnostics.json`, `diagram.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct PacketAnalysis {
    pub ast: PacketDslAst,
    /// Parser findings.
    pub parse: Vec<PacketDslDiagnostic>,
    /// Validator findings followed by the normaliser's warnings; empty when
    /// the parser reported an error.
    pub validate: Vec<PacketDslDiagnostic>,
    /// `None` if any stage reported an error.
    pub diagram: Option<NormalizedPacketDiagram>,
    /// What the adapter threw, if it did.
    pub failure: Option<WireglyphError>,
}

/// Runs the packet stages and keeps what each produced.
pub fn analyze_packet(source: &str) -> PacketAnalysis {
    let mut parse = Vec::new();
    let ast = parse_packet_dsl(source, 0, 1, &mut parse);
    analyze_ast(ast, parse)
}

/// [`analyze_packet`] for an AST that came from elsewhere (a register map).
pub fn analyze_ast(ast: PacketDslAst, parse: Vec<PacketDslDiagnostic>) -> PacketAnalysis {
    let mut validate = Vec::new();
    let mut diagram = None;
    let mut failure = None;
    if !has_errors(&parse) {
        validate = validate_packet_ast(&ast);
        if !has_errors(&validate) {
            let normalized = normalize_packet(&ast, &mut validate);
            if !has_errors(&validate) {
                match adapt_to_normalized_packet_diagram(&normalized) {
                    Ok(d) => diagram = Some(d),
                    Err(e) => failure = Some(e),
                }
            }
        }
    }
    PacketAnalysis {
        ast,
        parse,
        validate,
        diagram,
        failure,
    }
}

fn single_svg(pages: Vec<RenderedSvgPage>, what: &str) -> Result<String, Diagnostics> {
    pages
        .into_iter()
        .next()
        .map(|page| page.svg)
        .ok_or_else(|| WireglyphError::plain(format!("{what}: empty SVG")).into())
}

/// `renderPacketSVG`: one SVG with the whole packet, whatever its height.
pub fn render_packet_svg(source: &str, options: &RenderOptions) -> Result<String, Diagnostics> {
    let compiled = compile_packet(source, 0, 1)?;
    let options = RenderOptions {
        paginate: false,
        standalone: true,
        ..options.clone()
    };
    let pages = render_packet_pages(&compiled.diagram, &options).map_err(Diagnostics::from)?;
    single_svg(pages, "packet")
}

/// `renderPacketSVGPages`: the pages of a packet and the warnings found.
pub fn render_packet_svg_pages(
    source: &str,
    options: &RenderOptions,
) -> Result<(Vec<RenderedSvgPage>, Vec<PacketDslDiagnostic>), Diagnostics> {
    let compiled = compile_packet(source, 0, 1)?;
    let options = RenderOptions {
        paginate: true,
        standalone: true,
        ..options.clone()
    };
    let pages = render_packet_pages(&compiled.diagram, &options).map_err(Diagnostics::from)?;
    let warnings = compiled
        .warnings
        .into_iter()
        .filter(|f| f.severity == Severity::Warning)
        .collect();
    Ok((pages, warnings))
}

/// `renderRegisterMapSVG`.
pub fn render_register_map_svg(
    source: &str,
    options: &RenderOptions,
) -> Result<String, Diagnostics> {
    let parsed = parse_register_map_dsl(source, 0, 1).map_err(Diagnostics::from)?;
    let compiled = compile_parsed(&parsed.ast, Vec::new())?;
    let options = RenderOptions {
        paginate: false,
        standalone: true,
        ..options.clone()
    };
    let pages = render_packet_pages(&compiled.diagram, &options).map_err(Diagnostics::from)?;
    single_svg(pages, "registermap")
}

/// `renderMemoryMapSVG`.
pub fn render_memory_map_svg(source: &str, options: &RenderOptions) -> Result<String, Diagnostics> {
    let parsed = parse_memory_map_dsl(source, 0, 1).map_err(Diagnostics::from)?;
    render_memory_map_from_parse(&parsed, options).map_err(Into::into)
}

/// `renderDipswSVG`.
pub fn render_dipsw_svg(source: &str, options: &RenderOptions) -> Result<String, Diagnostics> {
    let parsed = parse_dipsw_dsl(source, 1).map_err(Diagnostics::from)?;
    render_dipsw_from_parse(&parsed, options).map_err(Into::into)
}

/// `renderWireglyphSVG`: the language is detected from the source (a packet if
/// none matches).
pub fn render_wireglyph_svg(source: &str, options: &RenderOptions) -> Result<String, Diagnostics> {
    match detect_wireglyph_kind(source).unwrap_or(WireglyphKind::Packet) {
        WireglyphKind::RegisterMap => render_register_map_svg(source, options),
        WireglyphKind::MemoryMap => render_memory_map_svg(source, options),
        WireglyphKind::Dipsw => render_dipsw_svg(source, options),
        WireglyphKind::Packet => render_packet_svg(source, options),
    }
}

/// The options of a Puzzle request: palette, mono font stack, page body size
/// and font sizes from the request; standalone SVG without bands.
fn request_options(request: &Request<'_>, paginate: bool) -> RenderOptions {
    let options = request.options;
    let packet = &options.packet;
    let sizes = &packet.font_sizes;
    RenderOptions {
        width_mode: packet.width,
        standalone: true,
        paginate,
        font_family: Some(options.fonts.mono_stack()),
        font_sizes: FontSizeOverrides {
            title: None,
            meta: None,
            ruler: Some(sizes.ruler),
            label: Some(sizes.label),
            size: Some(sizes.size),
            value: Some(sizes.value),
            detail_title: Some(sizes.detail_title),
            detail_body: Some(sizes.detail_body),
            detail_stack: Some(sizes.detail_stack),
            badge: Some(sizes.badge),
        },
        id_prefix: request.id_prefix.to_owned(),
        content_width_mm: packet.body_width_mm,
        content_height_mm: packet.body_height_mm,
        min_font_pt: packet.min_font_pt,
        colors: options.palette.packet_colors(),
        bands: false,
    }
}

fn svg_of(xml: String, alt: &str) -> Result<Svg, Diagnostics> {
    Svg::from_xml(xml, alt)
        .ok_or_else(|| render_failure("the SVG has no readable root size").into())
}

/// Blanks a leading `packet` / `packet-beta` line (a `mermaid` fence starts its
/// packet that way) together with the blank and `%%` comment lines before it,
/// keeping every other line where it was so that diagnostics keep their line
/// numbers.
fn blank_packet_header(source: &str) -> Cow<'_, str> {
    let mut end = 0;
    for line in source.split_inclusive('\n') {
        end += line.len();
        let trimmed = js::trim(line);
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        let word = trimmed.to_ascii_lowercase();
        if word == "packet" || word == "packet-beta" {
            let newlines = source[..end].matches('\n').count();
            return Cow::Owned(format!("{}{}", "\n".repeat(newlines), &source[end..]));
        }
        break;
    }
    Cow::Borrowed(source)
}

/// A `packet` description (or a packet inside a `mermaid` fence): one SVG per
/// page. `Svg.alt` is the `title:`. Warnings of the validator are returned
/// with the result.
pub fn render_packet(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let source = blank_packet_header(request.source);
    let compiled = compile_packet(&source, 0, 1)?;
    let options = request_options(request, true);
    let pages = render_packet_pages(&compiled.diagram, &options).map_err(Diagnostics::from)?;
    let alt = compiled.diagram.title.as_str();
    let svgs = pages
        .into_iter()
        .map(|page| svg_of(page.svg, alt))
        .collect::<Result<Vec<_>, _>>()?;
    let mut rendered = Rendered::new(Output::Svg(svgs));
    rendered.warnings = to_diagnostics(&compiled.warnings);
    Ok(rendered)
}

/// A `registermap` description: one SVG. `Svg.alt` is the `title:` (empty if
/// the description has none).
pub fn render_register_map(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let lines_removed = parser::register::kind_header_lines(request.source);
    let parsed =
        parse_register_map_dsl(request.source, 0, 1 + lines_removed).map_err(Diagnostics::from)?;
    let compiled = compile_parsed(&parsed.ast, Vec::new())?;
    let options = request_options(request, false);
    let pages = render_packet_pages(&compiled.diagram, &options).map_err(Diagnostics::from)?;
    let page = pages
        .into_iter()
        .next()
        .ok_or_else(|| Diagnostics::from(render_failure("registermap: empty SVG")))?;
    let alt = if parsed.has_title {
        parsed.ast.title.as_str()
    } else {
        ""
    };
    let mut rendered = Rendered::new(Output::Svg(vec![svg_of(page.svg, alt)?]));
    rendered.warnings = to_diagnostics(&compiled.warnings);
    Ok(rendered)
}

/// A `memorymap` description: one SVG. `Svg.alt` is the `title:` (empty if
/// the description has none).
pub fn render_memory_map(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let lines_removed = parser::memorymap::kind_header_lines(request.source);
    let parsed =
        parse_memory_map_dsl(request.source, 0, 1 + lines_removed).map_err(Diagnostics::from)?;
    let options = request_options(request, false);
    let xml = render_memory_map_from_parse(&parsed, &options).map_err(Diagnostics::from)?;
    let alt = if parsed.has_title {
        parsed.ast.title.as_str()
    } else {
        ""
    };
    Ok(Rendered::new(Output::Svg(vec![svg_of(xml, alt)?])))
}

/// A `dipsw` description: one SVG, the table alone. `Svg.alt` is the `title:`
/// (empty if the description has none).
pub fn render_dipsw(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let parsed = parse_dipsw_dsl(request.source, 1).map_err(Diagnostics::from)?;
    let options = request_options(request, false);
    let xml = render_dipsw_from_parse(&parsed, &options).map_err(Diagnostics::from)?;
    let alt = if parsed.has_title {
        parsed.title.as_str()
    } else {
        ""
    };
    Ok(Rendered::new(Output::Svg(vec![svg_of(xml, alt)?])))
}

#[cfg(test)]
mod tests;
