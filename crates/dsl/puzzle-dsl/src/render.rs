//! `render`, `references` and the dispatch to the per-kind renderers.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Options, Output, Rendered, Request, Want, render_failure};

use crate::classify::Kind;
use crate::kinds::{self, KindRegistry, Registry};

/// Identifies the output of every renderer in cache keys. Bump it in the
/// commit that changes what any renderer crate writes for the same input
/// (`puzzle-dsl-*`, including `puzzle-dsl-core`). It is a plain string and
/// never derived from crate versions, which stay `0.0.0`.
pub const RENDERER_VERSION: &str = "4";

/// One description to render.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    pub kind: Kind,
    /// The text of the fence (or of the `WaveDrom` JSON file).
    pub source: &'a str,
    /// The files [`references`] named, as `(path as written, contents)`.
    pub files: &'a [(String, String)],
    /// Prefix for every SVG `id`, unique per figure of a document so that
    /// SVGs inlined into one HTML page do not collide (for example `f12-`).
    /// Empty leaves the library's own ids.
    pub id_prefix: &'a str,
}

impl<'a> Input<'a> {
    /// A description that reads no files, with no id prefix.
    pub fn new(kind: Kind, source: &'a str) -> Self {
        Self {
            kind,
            source,
            files: &[],
            id_prefix: "",
        }
    }
}

/// The relative paths of the files `source` reads: for `apidoc` its `source:`
/// value, none for every other kind.
pub fn references(kind: Kind, source: &str) -> Vec<String> {
    Registry::builtin().get(kind).references(source)
}

/// Renders a description. Warnings are dropped; use [`render_with_warnings`]
/// to keep them.
pub fn render(input: &Input, opts: &Options, want: Want) -> Result<Output, Diagnostics> {
    render_with_warnings(input, opts, want).map(|rendered| rendered.output)
}

/// [`render`] with the warnings of a successful render.
///
/// Errors carry the renderer's own codes (`PKT_E304`, `BM_E_*`, `IF_E_*`) with
/// positions relative to the description; see `puzzle_dsl::rebase`.
pub fn render_with_warnings(
    input: &Input,
    opts: &Options,
    want: Want,
) -> Result<Rendered, Diagnostics> {
    render_in(&Registry::builtin(), input, opts, want)
}

/// The CSS the HTML output of the renderers needs (`apidoc` fragments), with
/// the colours of `opts.palette` and the font lists of `opts.fonts`. Empty if
/// no renderer needs any. Embed it once in every HTML page that contains an
/// [`Output::Html`].
pub fn html_stylesheet(opts: &Options) -> String {
    kinds::apidoc::stylesheet(&opts.palette, &opts.fonts)
}

pub(crate) fn render_in(
    registry: &dyn KindRegistry,
    input: &Input,
    opts: &Options,
    want: Want,
) -> Result<Rendered, Diagnostics> {
    let request = Request {
        source: input.source,
        files: input.files,
        options: opts,
        id_prefix: input.id_prefix,
        want,
    };
    let mut kind = input.kind;
    let mut result = registry.get(kind).render(&request);
    if kind == Kind::Mermaid {
        // beautiful-mermaid refuses sources that belong to Wireglyph. The
        // classifier already sends those to Wireglyph; this catches the
        // difference of opinion, as the TypeScript glue did.
        if let Err(diagnostics) = &result
            && let Some(target) = route_target(diagnostics)
        {
            kind = target;
            result = registry.get(kind).render(&request);
        }
    }
    let rendered = result?;
    check(kind, want, &rendered)?;
    Ok(rendered)
}

/// The Wireglyph kind named by a `BM_E_ROUTE_WIREGYPH` diagnostic. Its message
/// starts with the kind beautiful-mermaid detected: `packet`, `packet-beta`,
/// `registermap` or `memorymap`.
fn route_target(diagnostics: &Diagnostics) -> Option<Kind> {
    let route = diagnostics
        .iter()
        .find(|d| d.code == kinds::BM_E_ROUTE_WIREGYPH)?;
    match route.message.split_whitespace().next()? {
        "packet" | "packet-beta" => Some(Kind::Packet),
        "registermap" => Some(Kind::RegisterMap),
        "memorymap" => Some(Kind::MemoryMap),
        _ => None,
    }
}

/// The contract every renderer must meet; a violation is a renderer bug and
/// reported as `E_DSL_RENDER` rather than passed on.
fn check(kind: Kind, want: Want, rendered: &Rendered) -> Result<(), Diagnostics> {
    let fail = |what: &str| -> Result<(), Diagnostics> {
        Err(render_failure(format!(
            "renderer for {kind} returned an invalid result: {what}"
        ))
        .into())
    };
    match &rendered.output {
        Output::Svg(svgs) => {
            if svgs.is_empty() {
                return fail("no SVG");
            }
            for svg in svgs {
                let size_ok = svg.width.is_finite()
                    && svg.height.is_finite()
                    && svg.width > 0.0
                    && svg.height > 0.0;
                if !size_ok {
                    return fail("an SVG without a positive size");
                }
                if !svg.xml.trim_start().starts_with("<svg") {
                    return fail("an SVG that does not start with <svg");
                }
            }
            Ok(())
        }
        Output::Html(html) => {
            if want != Want::Html || kind != Kind::ApiDoc {
                return fail("HTML where SVG was requested");
            }
            if html.trim().is_empty() {
                return fail("empty HTML");
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
