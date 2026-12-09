// Ported from sotola122/beautiful-mermaid src/theme.ts (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! Colours. beautiful-mermaid writes CSS custom properties and `color-mix()`;
//! Puzzle resolves every role to `#rrggbb` when it draws (the SVG goes through
//! Typst, which resolves neither).

use puzzle_dsl_core::{Color, MermaidColors, css_font_stack};
use std::fmt::Write as _;

/// `MIX` of `theme.ts`: percentages of `fg` mixed into `bg`.
const MIX_TEXT_SEC: f64 = 60.0;
const MIX_TEXT_MUTED: f64 = 40.0;
const MIX_TEXT_FAINT: f64 = 25.0;
const MIX_LINE: f64 = 50.0;
const MIX_ARROW: f64 = 85.0;
const MIX_NODE_FILL: f64 = 3.0;
const MIX_NODE_STROKE: f64 = 20.0;
const MIX_GROUP_HEADER: f64 = 5.0;
const MIX_INNER_STROKE: f64 = 12.0;
const MIX_KEY_BADGE: f64 = 10.0;

/// Optional swimlane chrome (`SwimlaneTheme`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwimlaneTheme {
    pub lane_background: Option<Color>,
    pub alternate_lane_background: Option<Color>,
    pub lane_border: Option<Color>,
    pub lane_header_background: Option<Color>,
    pub lane_header_text: Option<Color>,
    pub lane_separator: Option<Color>,
}

/// The derived `--_…` variables of `buildStyleBlock`, as colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Option<Color>,
    pub text: Color,
    pub text_sec: Color,
    pub text_muted: Color,
    pub text_faint: Color,
    pub line: Color,
    pub arrow: Color,
    pub node_fill: Color,
    pub node_stroke: Color,
    pub group_fill: Color,
    pub group_hdr: Color,
    pub inner_stroke: Color,
    pub key_badge: Color,
    /// `--surface` (raw, may be unset).
    pub surface: Option<Color>,
    /// `--border` (raw, may be unset).
    pub border: Option<Color>,
}

impl Theme {
    /// Derives every role the way the `<style>` block of the original does.
    pub fn new(colors: &MermaidColors) -> Theme {
        let (bg, fg) = (colors.bg, colors.fg);
        let mix = |p: f64| fg.mix_percent(bg, p);
        Theme {
            bg,
            fg,
            accent: colors.accent,
            text: fg,
            text_sec: colors.muted.unwrap_or_else(|| mix(MIX_TEXT_SEC)),
            text_muted: colors.muted.unwrap_or_else(|| mix(MIX_TEXT_MUTED)),
            text_faint: mix(MIX_TEXT_FAINT),
            line: colors.line.unwrap_or_else(|| mix(MIX_LINE)),
            arrow: colors.accent.unwrap_or_else(|| mix(MIX_ARROW)),
            node_fill: colors.surface.unwrap_or_else(|| mix(MIX_NODE_FILL)),
            node_stroke: colors.border.unwrap_or_else(|| mix(MIX_NODE_STROKE)),
            group_fill: bg,
            group_hdr: mix(MIX_GROUP_HEADER),
            inner_stroke: mix(MIX_INNER_STROKE),
            key_badge: mix(MIX_KEY_BADGE),
            surface: colors.surface,
            border: colors.border,
        }
    }
}

/// `svgOpenTag` without the custom properties: only the page background remains, and only
/// when the SVG is not transparent. `width` and `height` are already formatted numbers.
pub fn svg_open_tag(width: &str, height: &str, theme: &Theme, transparent: bool) -> String {
    let style = if transparent {
        String::new()
    } else {
        format!(" style=\"background:{}\"", theme.bg)
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\"{style}>"
    )
}

/// `buildStyleBlock`: the font rules only. The colours are resolved in the elements, and the
/// Google Fonts `@import` is not written (the SVG must not reach out to the network).
/// `font` is a CSS `font-family` value; `mono` the one for `.mono`, when the diagram has one.
pub fn style_block(font: &str, mono: Option<&str>) -> String {
    let mut out = String::from("<style>\n");
    let _ = writeln!(out, "  text {{ font-family: {font}; }}");
    if let Some(mono) = mono {
        let _ = writeln!(out, "  .mono {{ font-family: {mono}; }}");
    }
    out.push_str("</style>");
    out
}

/// The CSS stack of the original: `'<family>', system-ui, sans-serif`.
pub fn default_font_stack(family: &str) -> String {
    css_font_stack(&[family.to_owned()], "system-ui, sans-serif")
}

/// The monospace stack of `MONO_FONT_STACK`.
pub fn default_mono_stack() -> String {
    "'JetBrains Mono', 'SF Mono', 'Fira Code', ui-monospace, monospace".to_owned()
}

/// `escapeAttr` of the renderers: `& " < >`.
pub fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}
