//! The document palette and the colour roles each renderer paints with.
//!
//! [`Palette`] is built from the theme tokens `ink`, `mute`, `faint`, `accent`
//! and `accent2` on a white page. Every renderer asks the palette for its own
//! role set ([`PacketColors`], [`MermaidColors`], [`TessalineColors`],
//! [`WaveDromColors`]); the mapping lives here, in one place, so the four
//! renderers stay visually consistent and the mapping is tested once.
//!
//! The `Default` of each role set is the TypeScript library's own default.
//! The parity tests render with those; production renders with the palette.

use crate::color::Color;

/// Share of the accent mixed into white for [`Palette::surface`]. Chosen so
/// that the bundled theme gives `#f4f6f9`.
const SURFACE_ACCENT_SHARE: f64 = 0.054;
/// Share of `mute` mixed into the background for [`Palette::border`].
const BORDER_MUTE_SHARE: f64 = 0.32;

/// Opaque colours of a document. All fields are public so that tests can build
/// any palette; production code uses [`Palette::from_tokens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Page background.
    pub bg: Color,
    /// Primary text and strong strokes (`ink`).
    pub ink: Color,
    /// Secondary text (`mute`).
    pub mute: Color,
    /// Lines, connectors and faint text (`faint`).
    pub faint: Color,
    /// The brand colour (`accent`).
    pub accent: Color,
    /// The second brand colour (`accent2`).
    pub accent2: Color,
    /// Fill tint of boxes and table headers: `accent` at 5.4 percent over `bg`.
    pub surface: Color,
    /// Box and group strokes: `mute` at 32 percent over `bg`.
    pub border: Color,
}

impl Palette {
    /// The palette for a page of the given background from the five theme
    /// tokens; `surface` and `border` are derived.
    pub fn from_tokens_on(
        bg: Color,
        ink: Color,
        mute: Color,
        faint: Color,
        accent: Color,
        accent2: Color,
    ) -> Self {
        Self {
            bg,
            ink,
            mute,
            faint,
            accent,
            accent2,
            surface: accent.mix(bg, SURFACE_ACCENT_SHARE),
            border: mute.mix(bg, BORDER_MUTE_SHARE),
        }
    }

    /// The palette on a white page.
    pub fn from_tokens(
        ink: Color,
        mute: Color,
        faint: Color,
        accent: Color,
        accent2: Color,
    ) -> Self {
        Self::from_tokens_on(Color::WHITE, ink, mute, faint, accent, accent2)
    }

    /// The tokens of the bundled theme `@puzzle/blueprint`.
    pub fn blueprint() -> Self {
        Self::from_tokens(
            Color::rgb(0x16, 0x18, 0x1d),
            Color::rgb(0x5f, 0x65, 0x70),
            Color::rgb(0xa4, 0xa9, 0xb1),
            Color::rgb(0x2b, 0x57, 0x97),
            Color::rgb(0x3a, 0xa0, 0xc8),
        )
    }

    /// The palette the beautiful-mermaid goldens (`svg/palette.svg`) were
    /// exported with. Same tokens as [`Palette::blueprint`], but `border` is the
    /// exporter's hand-picked `#c9ced6` instead of the derived value.
    pub fn golden() -> Self {
        Self {
            border: Color::rgb(0xc9, 0xce, 0xd6),
            ..Self::blueprint()
        }
    }

    /// `front` at `opacity` composited over the page background.
    pub fn tint(&self, front: Color, opacity: f64) -> Color {
        front.mix(self.bg, opacity)
    }

    /// Roles of the packet, register map and memory map renderer.
    pub fn packet_colors(&self) -> PacketColors {
        PacketColors {
            title_bg: self.surface,
            meta_bg: self.tint(self.accent, 0.06),
            field_bg: self.tint(self.accent, 0.10),
            detail_bg: self.bg,
            detail_header_bg: self.tint(self.accent, 0.14),
            border: self.tint(self.accent, 0.28),
            border_strong: self.tint(self.accent, 0.45),
            grid: self.tint(self.accent, 0.18),
            text: self.ink,
            muted: self.mute,
            accent: self.accent.mix(self.ink, 0.55),
            connector: self.faint,
        }
    }

    /// Roles of the Mermaid renderer. Every optional colour is given, so the
    /// renderer never derives one from `bg` and `fg`.
    pub fn mermaid_colors(&self) -> MermaidColors {
        MermaidColors {
            bg: self.bg,
            fg: self.ink,
            line: Some(self.faint),
            accent: Some(self.accent),
            muted: Some(self.mute),
            surface: Some(self.surface),
            border: Some(self.border),
        }
    }

    /// Roles of the interface specification renderer (SVG and the CSS
    /// variables of the HTML fragment).
    pub fn tessaline_colors(&self) -> TessalineColors {
        TessalineColors {
            bg: self.bg,
            bg_soft: self.surface,
            border: self.tint(self.accent, 0.24),
            border_strong: self.tint(self.accent, 0.45),
            text: self.ink,
            muted: self.mute,
            accent: self.accent,
            accent_soft: self.accent2,
            header_end: self.accent.mix(self.accent2, 0.6),
            header_text: self.bg,
            row_alt: self.tint(self.accent, 0.03),
            row_hover: self.tint(self.accent, 0.09),
            code_bg: self.tint(self.accent, 0.09),
            code_text: self.accent.mix(self.ink, 0.6),
            chip_bg: self.tint(self.accent, 0.09),
            chip_text: self.accent,
            badge_bg: self.surface,
            badge_text: self.accent.mix(self.ink, 0.6),
        }
    }

    /// Roles of the `WaveDrom` renderer.
    pub fn wavedrom_colors(&self) -> WaveDromColors {
        WaveDromColors {
            stroke: self.ink,
            text: self.ink,
            muted: self.mute,
            grid: self.faint,
            accent: self.accent,
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::blueprint()
    }
}

/// Colours of Wireglyph's packet, register map and memory map SVG.
/// The field names are Wireglyph's palette keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketColors {
    pub title_bg: Color,
    pub meta_bg: Color,
    pub field_bg: Color,
    pub detail_bg: Color,
    pub detail_header_bg: Color,
    pub border: Color,
    pub border_strong: Color,
    pub grid: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub connector: Color,
}

impl Default for PacketColors {
    /// Wireglyph's neutral grey palette (`svgParityTokens.colors`).
    fn default() -> Self {
        let c = |r, g, b| Color::rgb(r, g, b);
        Self {
            title_bg: c(0xe8, 0xea, 0xef),
            meta_bg: c(0xfa, 0xfa, 0xfa),
            field_bg: c(0xf4, 0xf5, 0xf7),
            detail_bg: c(0xff, 0xff, 0xff),
            detail_header_bg: c(0xec, 0xee, 0xf2),
            border: c(0xc5, 0xc9, 0xd1),
            border_strong: c(0x9a, 0xa1, 0xad),
            grid: c(0xd8, 0xdb, 0xe2),
            text: c(0x11, 0x18, 0x27),
            muted: c(0x4b, 0x55, 0x63),
            accent: c(0x3f, 0x4a, 0x5c),
            connector: c(0x6b, 0x72, 0x80),
        }
    }
}

/// beautiful-mermaid's `DiagramColors`: `bg` and `fg` are required, the rest
/// fall back to `color-mix()` derivations from `bg` and `fg` when `None`.
/// The renderer resolves those mixes to hex with [`Color::mix_percent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MermaidColors {
    pub bg: Color,
    pub fg: Color,
    pub line: Option<Color>,
    pub accent: Option<Color>,
    pub muted: Option<Color>,
    pub surface: Option<Color>,
    pub border: Option<Color>,
}

impl Default for MermaidColors {
    /// beautiful-mermaid's defaults (`DEFAULTS`): zinc on white, nothing else set.
    fn default() -> Self {
        Self {
            bg: Color::rgb(0xff, 0xff, 0xff),
            fg: Color::rgb(0x27, 0x27, 0x2a),
            line: None,
            accent: None,
            muted: None,
            surface: None,
            border: None,
        }
    }
}

/// Colours of Tessaline's SVG and of the CSS variables (`--if-*`) of its HTML
/// fragment. `header_fill` of the SVG is `accent`, its alternate row is `row_alt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TessalineColors {
    pub bg: Color,
    pub bg_soft: Color,
    pub border: Color,
    /// Stroke of the SVG table cells.
    pub border_strong: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    /// End colour of the HTML table header gradient (it starts at `accent`).
    pub header_end: Color,
    pub header_text: Color,
    pub row_alt: Color,
    pub row_hover: Color,
    pub code_bg: Color,
    pub code_text: Color,
    pub chip_bg: Color,
    pub chip_text: Color,
    pub badge_bg: Color,
    pub badge_text: Color,
}

impl Default for TessalineColors {
    /// The constants of `renderer-svg.ts` and the `:root` block of `styles.css`
    /// (translucent borders flattened over white).
    fn default() -> Self {
        let c = |r, g, b| Color::rgb(r, g, b);
        Self {
            bg: c(0xff, 0xff, 0xff),
            bg_soft: c(0xee, 0xf7, 0xfd),
            border: c(0xc2, 0xd8, 0xeb),
            border_strong: c(0x8f, 0xb6, 0xd6),
            text: c(0x18, 0x22, 0x30),
            muted: c(0x4b, 0x64, 0x78),
            accent: c(0x00, 0x5e, 0xad),
            accent_soft: c(0x58, 0xa9, 0xde),
            header_end: c(0x2d, 0x88, 0xc8),
            header_text: c(0xff, 0xff, 0xff),
            row_alt: c(0xf6, 0xfb, 0xff),
            row_hover: c(0xe8, 0xf4, 0xfb),
            code_bg: c(0xe8, 0xf4, 0xfb),
            code_text: c(0x00, 0x3f, 0x78),
            chip_bg: c(0xe8, 0xf4, 0xfb),
            chip_text: c(0x00, 0x5e, 0xad),
            badge_bg: c(0xee, 0xf7, 0xfd),
            badge_text: c(0x1d, 0x4f, 0x73),
        }
    }
}

/// Colours of the `WaveDrom` renderer. The fills of the data states stay the
/// skin's own pastel fills; only these foreground roles follow the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveDromColors {
    /// Signal strokes and arrows.
    pub stroke: Color,
    /// Signal names, data labels, headings.
    pub text: Color,
    /// Tick and bit labels.
    pub muted: Color,
    /// Grid lines and hscale ticks.
    pub grid: Color,
    /// Edge markers and annotations.
    pub accent: Color,
}

impl Default for WaveDromColors {
    /// The default skin of wavedrom-cli: black ink, grey grid, blue accent.
    fn default() -> Self {
        Self {
            stroke: Color::rgb(0x00, 0x00, 0x00),
            text: Color::rgb(0x00, 0x00, 0x00),
            muted: Color::rgb(0xaa, 0xaa, 0xaa),
            grid: Color::rgb(0x88, 0x88, 0x88),
            accent: Color::rgb(0x00, 0x41, 0xc4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(c: Color) -> String {
        c.to_hex()
    }

    #[test]
    fn blueprint_surface_is_the_golden_surface() {
        let p = Palette::blueprint();
        assert_eq!(hex(p.surface), "#f4f6f9");
        assert_eq!(p.bg, Color::WHITE);
        assert_eq!(Palette::default(), p);
    }

    #[test]
    fn golden_palette_differs_only_in_border() {
        let (g, b) = (Palette::golden(), Palette::blueprint());
        assert_eq!(hex(g.border), "#c9ced6");
        assert_eq!(
            Palette {
                border: b.border,
                ..g
            },
            b
        );
    }

    #[test]
    fn derived_border_of_the_blueprint() {
        assert_eq!(hex(Palette::blueprint().border), "#ccced1");
    }

    #[test]
    fn packet_colors_of_the_blueprint() {
        let c = Palette::blueprint().packet_colors();
        let got = [
            ("title_bg", c.title_bg),
            ("meta_bg", c.meta_bg),
            ("field_bg", c.field_bg),
            ("detail_bg", c.detail_bg),
            ("detail_header_bg", c.detail_header_bg),
            ("border", c.border),
            ("border_strong", c.border_strong),
            ("grid", c.grid),
            ("text", c.text),
            ("muted", c.muted),
            ("accent", c.accent),
            ("connector", c.connector),
        ]
        .map(|(name, color)| format!("{name}={}", hex(color)))
        .join(" ");
        assert_eq!(
            got,
            "title_bg=#f4f6f9 meta_bg=#f2f5f9 field_bg=#eaeef5 detail_bg=#ffffff \
             detail_header_bg=#e1e7f0 border=#c4d0e2 border_strong=#a0b3d0 grid=#d9e1ec \
             text=#16181d muted=#5f6570 accent=#223b60 connector=#a4a9b1"
        );
    }

    #[test]
    fn tessaline_and_wavedrom_colors_of_the_blueprint() {
        let p = Palette::blueprint();
        let t = p.tessaline_colors();
        let got = [
            ("bg", t.bg),
            ("bg_soft", t.bg_soft),
            ("border", t.border),
            ("border_strong", t.border_strong),
            ("text", t.text),
            ("muted", t.muted),
            ("accent", t.accent),
            ("accent_soft", t.accent_soft),
            ("header_end", t.header_end),
            ("header_text", t.header_text),
            ("row_alt", t.row_alt),
            ("row_hover", t.row_hover),
            ("code_bg", t.code_bg),
            ("code_text", t.code_text),
            ("chip_bg", t.chip_bg),
            ("chip_text", t.chip_text),
            ("badge_bg", t.badge_bg),
            ("badge_text", t.badge_text),
        ]
        .map(|(name, color)| format!("{name}={}", hex(color)))
        .join(" ");
        assert_eq!(
            got,
            "bg=#ffffff bg_soft=#f4f6f9 border=#ccd7e6 border_strong=#a0b3d0 text=#16181d \
             muted=#5f6570 accent=#2b5797 accent_soft=#3aa0c8 header_end=#3174ab \
             header_text=#ffffff row_alt=#f9fafc row_hover=#ecf0f6 code_bg=#ecf0f6 \
             code_text=#233e66 chip_bg=#ecf0f6 chip_text=#2b5797 badge_bg=#f4f6f9 \
             badge_text=#233e66"
        );
        let w = p.wavedrom_colors();
        assert_eq!(
            [w.stroke, w.text, w.muted, w.grid, w.accent].map(hex),
            ["#16181d", "#16181d", "#5f6570", "#a4a9b1", "#2b5797"]
        );
    }

    #[test]
    fn mermaid_colors_give_every_optional_role() {
        let c = Palette::golden().mermaid_colors();
        assert_eq!(hex(c.bg), "#ffffff");
        assert_eq!(hex(c.fg), "#16181d");
        assert_eq!(c.line.map(hex).as_deref(), Some("#a4a9b1"));
        assert_eq!(c.accent.map(hex).as_deref(), Some("#2b5797"));
        assert_eq!(c.muted.map(hex).as_deref(), Some("#5f6570"));
        assert_eq!(c.surface.map(hex).as_deref(), Some("#f4f6f9"));
        assert_eq!(c.border.map(hex).as_deref(), Some("#c9ced6"));
    }

    #[test]
    fn defaults_are_the_typescript_defaults() {
        assert_eq!(hex(PacketColors::default().title_bg), "#e8eaef");
        assert_eq!(hex(MermaidColors::default().fg), "#27272a");
        assert!(MermaidColors::default().line.is_none());
        assert_eq!(hex(TessalineColors::default().accent), "#005ead");
    }

    #[test]
    fn dark_page_tints_toward_the_page() {
        let dark = Palette::from_tokens_on(
            Color::rgb(0, 0, 0),
            Color::WHITE,
            Color::rgb(200, 200, 200),
            Color::rgb(120, 120, 120),
            Color::rgb(0x2b, 0x57, 0x97),
            Color::rgb(0x3a, 0xa0, 0xc8),
        );
        assert_eq!(dark.packet_colors().detail_bg, Color::BLACK);
        assert!(dark.surface.r < 0x20);
    }
}
