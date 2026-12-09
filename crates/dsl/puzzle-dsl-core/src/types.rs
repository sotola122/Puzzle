//! The types every renderer crate and `puzzle-dsl` exchange.

use puzzle_diag::Diagnostics;
use serde::{Deserialize, Serialize};

use crate::palette::Palette;
use crate::xml::css_font_stack;

/// What the caller wants back. Only `apidoc` can honour [`Want::Html`]; every
/// other renderer ignores the request and returns SVG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Want {
    Svg,
    Html,
}

/// One rendered SVG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Svg {
    /// A complete `<svg>` document without XML declaration.
    pub xml: String,
    /// Natural size in CSS pixels (1 px = 1/96 inch): the root `width` and
    /// `height` with their units converted, or the `viewBox` size if the root
    /// has none. See [`crate::xml::svg_root_size`].
    pub width: f64,
    pub height: f64,
    /// The figure caption: the `title:` of packet, register map and memory map
    /// descriptions. Empty for the other kinds.
    pub alt: String,
}

impl Svg {
    /// An SVG whose size is read from the root element of `xml`.
    /// Returns `None` if the root carries no usable size.
    pub fn from_xml(xml: String, alt: impl Into<String>) -> Option<Self> {
        let (width, height) = crate::xml::svg_root_size(&xml)?;
        Some(Self {
            xml,
            width,
            height,
            alt: alt.into(),
        })
    }
}

/// The result of rendering one description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Output {
    /// SVGs in page order. Packets give one per page, everything else one.
    Svg(Vec<Svg>),
    /// An HTML fragment (`apidoc` with [`Want::Html`] and `renderer: html`).
    Html(String),
}

/// An [`Output`] and the warnings found while producing it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub output: Output,
    pub warnings: Diagnostics,
}

impl Rendered {
    pub fn new(output: Output) -> Self {
        Self {
            output,
            warnings: Diagnostics::new(),
        }
    }
}

/// Font family lists of the theme (`[fonts] body` and `mono`), in preference
/// order. They are written into SVG `font-family` as CSS font stacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    pub body: Vec<String>,
    pub mono: Vec<String>,
}

impl Fonts {
    /// `'Inter','Noto Sans CJK JP',sans-serif`: every family single-quoted,
    /// comma-separated without spaces, then the generic family. Quotes,
    /// backslashes, semicolons, braces and angle brackets are dropped from names.
    pub fn body_stack(&self) -> String {
        css_font_stack(&self.body, "sans-serif")
    }

    /// Like [`Fonts::body_stack`] with the generic family `monospace`.
    pub fn mono_stack(&self) -> String {
        css_font_stack(&self.mono, "monospace")
    }
}

impl Default for Fonts {
    /// The font lists of the bundled theme.
    fn default() -> Self {
        Self {
            body: vec!["Inter".to_owned(), "Noto Sans CJK JP".to_owned()],
            mono: vec![
                "Intel One Mono".to_owned(),
                "Noto Sans Mono CJK JP".to_owned(),
            ],
        }
    }
}

/// `[dsl.packet] width`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketWidth {
    /// The SVG is drawn for the body width: no scaling happens on the page, so
    /// `font-sizes` are the printed sizes in pt.
    Available,
    /// The SVG keeps its layout width and is scaled by the page.
    Fixed,
}

/// `[dsl.packet.font-sizes]` in pt (Wireglyph's `fonts`, minus `title` and `meta`
/// which Puzzle does not draw).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacketFontSizes {
    pub ruler: f64,
    pub label: f64,
    pub size: f64,
    pub value: f64,
    pub detail_title: f64,
    pub detail_body: f64,
    pub detail_stack: f64,
    pub badge: f64,
}

impl Default for PacketFontSizes {
    /// Wireglyph's defaults (`svgParityTokens.fonts`).
    fn default() -> Self {
        Self {
            ruler: 7.5,
            label: 9.5,
            size: 8.0,
            value: 8.5,
            detail_title: 10.0,
            detail_body: 8.0,
            detail_stack: 8.5,
            badge: 8.0,
        }
    }
}

/// Everything packet, register map and memory map renderers need beyond the palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacketOptions {
    /// Body width in mm (the theme's `[page] body-width-mm`).
    pub body_width_mm: f64,
    /// Body height in mm (`body-height-mm`); the page budget of paginated packets.
    pub body_height_mm: f64,
    pub width: PacketWidth,
    pub font_sizes: PacketFontSizes,
    /// Smallest printed label size in pt; Wireglyph's `minFontPt`.
    pub min_font_pt: f64,
}

impl Default for PacketOptions {
    /// The body of the bundled theme: 160 mm by 239 mm, available width.
    fn default() -> Self {
        Self {
            body_width_mm: 160.0,
            body_height_mm: 239.0,
            width: PacketWidth::Available,
            font_sizes: PacketFontSizes::default(),
            min_font_pt: 8.0,
        }
    }
}

/// Rendering options shared by all fences of a build.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Options {
    pub palette: Palette,
    pub fonts: Fonts,
    pub packet: PacketOptions,
}

/// What a renderer crate's entry function receives. Built by `puzzle-dsl` from
/// its `Input`; renderer tests build it directly.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The text of the fence (or of the `WaveDrom` JSON file).
    pub source: &'a str,
    /// Files the description reads, as `(path as written, contents)`.
    pub files: &'a [(String, String)],
    pub options: &'a Options,
    /// Prefix of every SVG `id` and of every reference to one, so that several
    /// SVGs inlined into one HTML page do not collide. Sanitised with
    /// [`crate::xml::svg_id`]. Empty: the ids are exactly the library's.
    pub id_prefix: &'a str,
    pub want: Want,
}

impl<'a> Request<'a> {
    /// The contents of a file listed in `files`.
    pub fn file(&self, path: &str) -> Option<&'a str> {
        self.files
            .iter()
            .find(|(name, _)| name == path)
            .map(|(_, text)| text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_stacks_quote_each_family_and_end_with_the_generic_one() {
        let fonts = Fonts::default();
        assert_eq!(fonts.body_stack(), "'Inter','Noto Sans CJK JP',sans-serif");
        assert_eq!(
            fonts.mono_stack(),
            "'Intel One Mono','Noto Sans Mono CJK JP',monospace"
        );
    }

    #[test]
    fn request_finds_files_by_the_path_as_written() {
        let files = vec![("a/b.yml".to_owned(), "x".to_owned())];
        let options = Options::default();
        let request = Request {
            source: "",
            files: &files,
            options: &options,
            id_prefix: "",
            want: Want::Svg,
        };
        assert_eq!(request.file("a/b.yml"), Some("x"));
        assert_eq!(request.file("b.yml"), None);
    }

    #[test]
    fn svg_from_xml_reads_the_root_size() {
        let svg = Svg::from_xml(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20" width="96px" height="1in"></svg>"#
                .to_owned(),
            "cap",
        )
        .unwrap();
        assert_eq!((svg.width, svg.height), (96.0, 96.0));
        assert_eq!(svg.alt, "cap");
        assert!(Svg::from_xml("<svg></svg>".to_owned(), "").is_none());
    }

    #[test]
    fn output_survives_a_json_round_trip() {
        // The build caches Output as JSON.
        for output in [
            Output::Svg(vec![Svg {
                xml: "<svg/>".into(),
                width: 1.5,
                height: 2.0,
                alt: "a".into(),
            }]),
            Output::Html("<p>x</p>".into()),
        ] {
            let json = serde_json::to_string(&output).unwrap();
            assert_eq!(serde_json::from_str::<Output>(&json).unwrap(), output);
        }
    }
}
