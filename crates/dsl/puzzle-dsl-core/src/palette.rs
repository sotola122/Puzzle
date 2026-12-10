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
    /// The `tip` alert colour: success states.
    pub success: Color,
    /// The `note` alert colour: informational states.
    pub info: Color,
    /// The `important` alert colour.
    pub important: Color,
    /// The `warning` alert colour.
    pub warn: Color,
    /// The `caution` alert colour: errors and dangerous states.
    pub danger: Color,
    /// The fill of code.
    pub code: Color,
}

impl Palette {
    /// The palette for a page of the given background from the five theme
    /// tokens; `surface` and `border` are derived. The alert and code roles
    /// are borrowed from the tokens (`info` is `accent`, `success` is `accent2`,
    /// `warn` is `mute`, `danger` is `ink`) until [`Palette::with_status`] gives
    /// the colour theme's own.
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
            success: accent2,
            info: accent,
            important: accent.mix(accent2, 0.5),
            warn: mute,
            danger: ink,
            code: accent.mix(bg, SURFACE_ACCENT_SHARE),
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

    /// The same palette with the alert and code roles of a colour theme.
    #[must_use]
    pub fn with_status(self, status: Status) -> Self {
        Self {
            success: status.success,
            info: status.info,
            important: status.important,
            warn: status.warn,
            danger: status.danger,
            code: status.code,
            ..self
        }
    }

    /// The tokens and roles of the bundled colour theme `blue` (the default
    /// of `@puzzle/blueprint`).
    pub fn blueprint() -> Self {
        Self::from_tokens(
            Color::rgb(0x16, 0x18, 0x1d),
            Color::rgb(0x5f, 0x65, 0x70),
            Color::rgb(0xa4, 0xa9, 0xb1),
            Color::rgb(0x2b, 0x57, 0x97),
            Color::rgb(0x3a, 0xa0, 0xc8),
        )
        .with_status(Status {
            success: Color::rgb(0x1b, 0x7a, 0x55),
            info: Color::rgb(0x2b, 0x57, 0x97),
            important: Color::rgb(0x5b, 0x4b, 0xb5),
            warn: Color::rgb(0xa8, 0x6a, 0x00),
            danger: Color::rgb(0xc8, 0x10, 0x2e),
            code: Color::rgb(0xf5, 0xf6, 0xf6),
        })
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
            region_accent: self.tint(self.accent, 0.14),
            region_note: self.tint(self.success, 0.10),
            region_warn: self.tint(self.warn, 0.12),
            region_error: self.tint(self.danger, 0.10),
            region_fixed: self.tint(self.mute, 0.12),
            region_muted: self.tint(self.mute, 0.04),
            gap_bg: self.tint(self.mute, 0.04),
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

    /// A status colour as the interface specification's chips and badges
    /// carry it: a light fill, a dark text and a border, all from `colour`.
    fn tone(&self, colour: Color) -> Tone {
        Tone {
            bg: self.tint(colour, 0.10),
            text: colour.mix(self.ink, 0.75),
            border: self.tint(colour, 0.30),
        }
    }

    /// Roles of the interface specification renderer (SVG and the CSS
    /// variables of the HTML fragment).
    pub fn tessaline_colors(&self) -> TessalineColors {
        // One colour per transport, in the order of [`TRANSPORT_CHIPS`]: the
        // palette's own colours and halfway mixes of them, so that a greyscale
        // palette gives greys.
        let halfway = |a: Color, b: Color| a.mix(b, 0.5);
        let transports = [
            self.success,
            self.info,
            self.warn,
            self.important,
            self.accent2,
            self.danger,
            halfway(self.warn, self.danger),
            halfway(self.important, self.info),
            self.accent,
            self.mute,
            halfway(self.info, self.accent2),
            halfway(self.success, self.accent2),
            halfway(self.success, self.info),
        ]
        .map(|colour| self.tone(colour));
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
            chip_border: self.tint(self.accent, 0.28),
            soft_border: self.tint(self.mute, 0.26),
            success: self.tone(self.success),
            info: self.tone(self.info),
            warn: self.tone(self.warn),
            danger: self.tone(self.danger),
            // The code fill itself is the same grey in several colour themes; a little of
            // the accent keeps the colour themes apart.
            example_bg: self.accent.mix(self.code, 0.05),
            example_text: self.ink,
            transports,
        }
    }

    /// Roles of the `WaveDrom` renderer. The fills of the data states (wave
    /// codes `2` to `9`) are light tints of the palette's colours.
    pub fn wavedrom_colors(&self) -> WaveDromColors {
        WaveDromColors {
            stroke: self.ink,
            text: self.ink,
            muted: self.mute,
            grid: self.faint,
            accent: self.accent,
            backgrounds: [
                self.bg,
                self.tint(self.warn, 0.22),
                self.tint(self.accent2, 0.25),
                self.tint(self.info, 0.20),
                self.tint(self.success, 0.22),
                self.tint(self.important, 0.22),
                self.tint(self.accent, 0.16),
                self.tint(self.danger, 0.14),
            ],
        }
    }
}

/// The alert and code roles of a colour theme, for [`Palette::with_status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// `tip`.
    pub success: Color,
    /// `note`.
    pub info: Color,
    /// `important`.
    pub important: Color,
    /// `warning`.
    pub warn: Color,
    /// `caution`.
    pub danger: Color,
    /// The fill of code.
    pub code: Color,
}

/// The transports whose chips the interface specification colours, in the
/// order of [`TessalineColors::transports`].
pub const TRANSPORT_CHIPS: [&str; 13] = [
    "http",
    "mqtt",
    "webhook",
    "websocket",
    "sse",
    "kafka",
    "amqp",
    "grpc",
    "graphql",
    "jsonrpc",
    "file",
    "cloudevents",
    "ble-gatt",
];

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
    /// Memory map regions of preset `accent`, `note`, `warn`, `error`,
    /// `fixed` and `muted`; the other presets use `field_bg`.
    pub region_accent: Color,
    pub region_note: Color,
    pub region_warn: Color,
    pub region_error: Color,
    pub region_fixed: Color,
    pub region_muted: Color,
    /// A gap between memory map regions.
    pub gap_bg: Color,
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
            region_accent: c(0xe8, 0xea, 0xef),
            region_note: c(0xf4, 0xf5, 0xf7),
            region_warn: c(0xf7, 0xf1, 0xe8),
            region_error: c(0xf6, 0xec, 0xec),
            region_fixed: c(0xec, 0xee, 0xf2),
            region_muted: c(0xfa, 0xfa, 0xfa),
            gap_bg: c(0xfa, 0xfa, 0xfa),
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

/// The three colours of a chip or badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub bg: Color,
    pub text: Color,
    pub border: Color,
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
    /// Border of a chip.
    pub chip_border: Color,
    /// Border of a badge and of the neutral chips.
    pub soft_border: Color,
    /// The `2xx` status and `required`.
    pub success: Tone,
    /// The `3xx` status and `optional`.
    pub info: Tone,
    /// The `4xx` status.
    pub warn: Tone,
    /// The `5xx` status.
    pub danger: Tone,
    /// An example block.
    pub example_bg: Color,
    pub example_text: Color,
    /// The chip of each transport, in the order of [`TRANSPORT_CHIPS`].
    pub transports: [Tone; 13],
}

impl Default for TessalineColors {
    /// The constants of `renderer-svg.ts` and the `:root` block of `styles.css`
    /// (translucent borders flattened over white).
    fn default() -> Self {
        let c = |r, g, b| Color::rgb(r, g, b);
        let tone = |bg: Color, text: Color, rgb: Color| Tone {
            bg,
            text,
            border: rgb.mix(Color::WHITE, 0.28),
        };
        let chip = |bg: u32, text: u32, border: u32| {
            let rgb = |v: u32| {
                let [_, r, g, b] = v.to_be_bytes();
                Color::rgb(r, g, b)
            };
            Tone {
                bg: rgb(bg),
                text: rgb(text),
                border: rgb(border),
            }
        };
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
            chip_border: c(99, 102, 241).mix(Color::WHITE, 0.25),
            soft_border: c(148, 163, 184).mix(Color::WHITE, 0.28),
            success: tone(c(0xec, 0xfd, 0xf5), c(0x16, 0x65, 0x34), c(34, 197, 94)),
            info: tone(c(0xef, 0xf6, 0xff), c(0x1d, 0x4e, 0xd8), c(59, 130, 246)),
            warn: tone(c(0xff, 0xf7, 0xed), c(0xc2, 0x41, 0x0c), c(249, 115, 22)),
            danger: tone(c(0xfe, 0xf2, 0xf2), c(0xb9, 0x1c, 0x1c), c(239, 68, 68)),
            example_bg: c(0x0f, 0x17, 0x2a),
            example_text: c(0xe5, 0xe7, 0xeb),
            transports: [
                chip(0x00ec_fdf5, 0x0004_7857, 0x00a7_f3d0),
                chip(0x00ef_f6ff, 0x001d_4ed8, 0x00bf_dbfe),
                chip(0x00ff_f7ed, 0x00c2_410c, 0x00fe_d7aa),
                chip(0x00f5_f3ff, 0x006d_28d9, 0x00dd_d6fe),
                chip(0x00f0_fdfa, 0x000f_766e, 0x0099_f6e4),
                chip(0x00fd_f2f8, 0x00be_185d, 0x00fb_cfe8),
                chip(0x00fe_fce8, 0x00a1_6207, 0x00fd_e68a),
                chip(0x00ee_f2ff, 0x0043_38ca, 0x00c7_d2fe),
                chip(0x00fd_f4ff, 0x00a2_1caf, 0x00f5_d0fe),
                chip(0x00f8_fafc, 0x0033_4155, 0x00cb_d5e1),
                chip(0x00ec_feff, 0x000e_7490, 0x00a5_f3fc),
                chip(0x00f0_fdf4, 0x0015_803d, 0x00bb_f7d0),
                chip(0x00f0_fdfa, 0x0011_5e59, 0x005e_ead4),
            ],
        }
    }
}

/// Colours of the `WaveDrom` renderer: the foreground roles and the fills of the data
/// states. `Default` is the skin's own, pastel fills included.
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
    /// Fills of the data states, wave codes `2` to `9`.
    pub backgrounds: [Color; 8],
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
            backgrounds: [
                Color::rgb(0xff, 0xff, 0xff),
                Color::rgb(0xf7, 0xf7, 0xa1),
                Color::rgb(0xf9, 0xd4, 0x9f),
                Color::rgb(0xad, 0xde, 0xff),
                Color::rgb(0xac, 0xd5, 0xb6),
                Color::rgb(0xa4, 0xab, 0xe1),
                Color::rgb(0xe8, 0xa8, 0xf0),
                Color::rgb(0xfb, 0xda, 0xda),
            ],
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

    fn grey(c: Color) -> bool {
        c.r == c.g && c.g == c.b
    }

    #[test]
    fn a_greyscale_palette_gives_greys_in_every_role() {
        let g = |v| Color::rgb(v, v, v);
        let palette = Palette::from_tokens(g(0x14), g(0x44), g(0x8a), g(0x1f), g(0x5a))
            .with_status(Status {
                success: g(0x3a),
                info: g(0x1f),
                important: g(0x2a),
                warn: g(0x4a),
                danger: g(0x14),
                code: g(0xf6),
            });
        let p = palette.packet_colors();
        let t = palette.tessaline_colors();
        let w = palette.wavedrom_colors();
        let m = palette.mermaid_colors();
        let mut all = vec![
            p.title_bg,
            p.meta_bg,
            p.field_bg,
            p.detail_bg,
            p.detail_header_bg,
            p.border,
            p.border_strong,
            p.grid,
            p.text,
            p.muted,
            p.accent,
            p.connector,
            p.region_accent,
            p.region_note,
            p.region_warn,
            p.region_error,
            p.region_fixed,
            p.region_muted,
            p.gap_bg,
            t.bg,
            t.bg_soft,
            t.border,
            t.border_strong,
            t.text,
            t.muted,
            t.accent,
            t.accent_soft,
            t.header_end,
            t.header_text,
            t.row_alt,
            t.row_hover,
            t.code_bg,
            t.code_text,
            t.chip_bg,
            t.chip_text,
            t.badge_bg,
            t.badge_text,
            t.chip_border,
            t.soft_border,
            t.example_bg,
            t.example_text,
            w.stroke,
            w.text,
            w.muted,
            w.grid,
            w.accent,
            m.bg,
            m.fg,
        ];
        all.extend(w.backgrounds);
        for tone in [t.success, t.info, t.warn, t.danger]
            .into_iter()
            .chain(t.transports)
        {
            all.extend([tone.bg, tone.text, tone.border]);
        }
        all.extend(
            [m.line, m.accent, m.muted, m.surface, m.border]
                .into_iter()
                .flatten(),
        );
        let colored: Vec<_> = all.into_iter().filter(|c| !grey(*c)).collect();
        assert_eq!(colored, []);
    }

    #[test]
    fn the_roles_of_the_default_palette_are_the_blue_theme_s() {
        let p = Palette::blueprint();
        assert_eq!(
            [p.success, p.info, p.important, p.warn, p.danger, p.code].map(hex),
            [
                "#1b7a55", "#2b5797", "#5b4bb5", "#a86a00", "#c8102e", "#f5f6f6"
            ]
        );
    }

    #[test]
    fn memory_map_regions_are_tints_of_the_palette() {
        let c = Palette::blueprint().packet_colors();
        assert_eq!(hex(c.region_accent), "#e1e7f0");
        assert_eq!(hex(c.region_error), "#fae7ea");
        assert_eq!(hex(c.gap_bg), "#f9f9f9");
    }
}
