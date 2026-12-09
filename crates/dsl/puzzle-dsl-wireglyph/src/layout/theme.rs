// Ported from Wireglyph (not publicly available) src/layout/theme.ts (MIT, Copyright (c) sotola122)
//
//! Render options and their resolution into fonts, colours and the print scale.

use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::js;
use crate::layout::tokens::{
    DEFAULT_FONTS, FontSizes, PACKET_A4_BODY_HEIGHT_MM, PACKET_A4_BODY_WIDTH_MM,
    PACKET_A4_MIN_LABEL_PT, PACKET_LAYOUT_WIDTH, PACKET_PT_PER_MM,
};
use puzzle_dsl_core::{PacketColors, PacketWidth, js_number, round_to_fixed};

/// The font stack when none is given.
pub const DEFAULT_FONT: &str = "'Noto Sans CJK JP','Yu Gothic','Meiryo',Arial,sans-serif";

/// Overrides of the authored font sizes in points. A value that is not finite
/// and positive is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FontSizeOverrides {
    pub title: Option<f64>,
    pub meta: Option<f64>,
    pub ruler: Option<f64>,
    pub label: Option<f64>,
    pub size: Option<f64>,
    pub value: Option<f64>,
    pub detail_title: Option<f64>,
    pub detail_body: Option<f64>,
    pub detail_stack: Option<f64>,
    pub badge: Option<f64>,
}

/// `PacketSvgRenderOptions` with the library's defaults (`Default`): a 180 mm
/// by 261 mm content box, available width, paginated, grey palette, title and
/// description bands drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// `available`: the drawing is sized for the content width. `fixed`: the
    /// same size here; only the unused inline (non-standalone) form differs.
    pub width_mode: PacketWidth,
    /// A standalone SVG carries `width` and `height` in mm; an inline one is
    /// scaled by CSS.
    pub standalone: bool,
    pub paginate: bool,
    /// A CSS font stack; empty or absent: [`DEFAULT_FONT`].
    pub font_family: Option<String>,
    pub font_sizes: FontSizeOverrides,
    /// Prefix of every `id` and of every reference to one.
    pub id_prefix: String,
    pub content_width_mm: f64,
    pub content_height_mm: f64,
    /// The smallest printed label size in pt.
    pub min_font_pt: f64,
    pub colors: PacketColors,
    /// Draw the title and description bands (`title:` and `meta:`) above the
    /// diagram. Puzzle sets this to `false` and uses the title as the
    /// figure caption.
    pub bands: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width_mode: PacketWidth::Available,
            standalone: false,
            paginate: true,
            font_family: None,
            font_sizes: FontSizeOverrides::default(),
            id_prefix: String::new(),
            content_width_mm: PACKET_A4_BODY_WIDTH_MM,
            content_height_mm: PACKET_A4_BODY_HEIGHT_MM,
            min_font_pt: PACKET_A4_MIN_LABEL_PT,
            colors: PacketColors::default(),
            bands: true,
        }
    }
}

/// `ResolvedPacketTheme`: font sizes in user units, the font stack, colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPacketTheme {
    pub fonts: FontSizes,
    pub font_family: String,
    pub colors: PacketColors,
    pub print_scale: f64,
    pub min_font_floor: f64,
}

/// Sizes that never print below the minimum font floor.
fn has_floor(key: &str) -> bool {
    matches!(key, "size" | "badge" | "detailBody")
}

fn authored(default: f64, over: Option<f64>) -> f64 {
    match over {
        Some(v) if v.is_finite() && v > 0.0 => v,
        _ => default,
    }
}

/// `resolvePacketTheme`. Fails with `PKT_E_MIN_FONT` if the label size would
/// print below the floor (a very wide content box with a small label size).
pub fn resolve_packet_theme(
    options: &RenderOptions,
) -> Result<ResolvedPacketTheme, WireglyphError> {
    let print_width_pt = options.content_width_mm * PACKET_PT_PER_MM;
    let print_scale = PACKET_LAYOUT_WIDTH / print_width_pt;
    let min_font_floor = options.min_font_pt * print_scale;
    let (d, o) = (DEFAULT_FONTS, options.font_sizes);
    let resolve = |key: &str, default: f64, over: Option<f64>| {
        let scaled = authored(default, over) * print_scale;
        let applied = if has_floor(key) {
            scaled.max(min_font_floor)
        } else {
            scaled
        };
        round_to_fixed(applied, 4)
    };
    let fonts = FontSizes {
        title: resolve("title", d.title, o.title),
        meta: resolve("meta", d.meta, o.meta),
        ruler: resolve("ruler", d.ruler, o.ruler),
        label: resolve("label", d.label, o.label),
        size: resolve("size", d.size, o.size),
        value: resolve("value", d.value, o.value),
        detail_title: resolve("detailTitle", d.detail_title, o.detail_title),
        detail_body: resolve("detailBody", d.detail_body, o.detail_body),
        detail_stack: resolve("detailStack", d.detail_stack, o.detail_stack),
        badge: resolve("badge", d.badge, o.badge),
    };
    if fonts.label < min_font_floor {
        return Err(WireglyphError::coded(
            codes::PKT_E_MIN_FONT,
            format!(
                "label {} < floor {}",
                js_number(fonts.label),
                js_number(min_font_floor)
            ),
            None,
        ));
    }
    let family = options
        .font_family
        .as_deref()
        .map(js::trim)
        .filter(|f| !f.is_empty())
        .unwrap_or(DEFAULT_FONT);
    Ok(ResolvedPacketTheme {
        fonts,
        font_family: validate_css_font_family(family)?.to_owned(),
        colors: options.colors,
        print_scale,
        min_font_floor,
    })
}

/// `validateCssFontFamily`: the stack is written into a `<style>` element and
/// an attribute, so it must not carry CSS or XML metacharacters. (The original
/// pattern also lists `</style` and `]]>`; both contain a rejected character.)
pub fn validate_css_font_family(font_family: &str) -> Result<&str, WireglyphError> {
    if font_family.contains([';', '{', '}', '<', '>']) {
        return Err(WireglyphError::plain(
            "Invalid fontFamily: contains CSS/XML metacharacters",
        ));
    }
    Ok(font_family)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_reproduce_the_library_defaults() {
        let theme = resolve_packet_theme(&RenderOptions::default()).unwrap();
        assert!((theme.print_scale - 30480.0 / 12960.0).abs() < 1e-12);
        assert_eq!(theme.fonts.label, 22.3426);
        assert_eq!(theme.fonts.size, 18.8148);
        assert_eq!(theme.fonts.title, 28.2222);
        assert_eq!(theme.font_family, DEFAULT_FONT);
        assert_eq!(theme.colors, PacketColors::default());
        assert!((theme.min_font_floor - 18.814_814_8).abs() < 1e-6);
    }

    #[test]
    fn a_narrower_box_scales_fonts_up() {
        let options = RenderOptions {
            content_width_mm: 160.0,
            ..RenderOptions::default()
        };
        let theme = resolve_packet_theme(&options).unwrap();
        // 1200 / (160 mm in pt) = 2.6458...
        assert_eq!(
            theme.fonts.label,
            round_to_fixed(9.5 * 1200.0 / (160.0 * 72.0 / 25.4), 4)
        );
    }

    #[test]
    fn floors_apply_to_size_badge_and_detail_body_only() {
        let options = RenderOptions {
            font_sizes: FontSizeOverrides {
                size: Some(1.0),
                badge: Some(1.0),
                detail_body: Some(1.0),
                ruler: Some(1.0),
                detail_stack: Some(1.0),
                ..FontSizeOverrides::default()
            },
            ..RenderOptions::default()
        };
        let theme = resolve_packet_theme(&options).unwrap();
        let floor = theme.min_font_floor;
        assert_eq!(theme.fonts.size, round_to_fixed(floor, 4));
        assert_eq!(theme.fonts.badge, round_to_fixed(floor, 4));
        assert_eq!(theme.fonts.detail_body, round_to_fixed(floor, 4));
        assert!(theme.fonts.ruler < floor);
        assert!(theme.fonts.detail_stack < floor);
    }

    #[test]
    fn invalid_overrides_are_ignored() {
        let options = RenderOptions {
            font_sizes: FontSizeOverrides {
                label: Some(f64::NAN),
                value: Some(-3.0),
                ruler: Some(0.0),
                ..FontSizeOverrides::default()
            },
            ..RenderOptions::default()
        };
        let default = resolve_packet_theme(&RenderOptions::default()).unwrap();
        let theme = resolve_packet_theme(&options).unwrap();
        assert_eq!(theme.fonts, default.fonts);
    }

    #[test]
    fn a_label_below_the_floor_is_reported_with_its_code() {
        let options = RenderOptions {
            font_sizes: FontSizeOverrides {
                label: Some(4.0),
                ..FontSizeOverrides::default()
            },
            ..RenderOptions::default()
        };
        let e = resolve_packet_theme(&options).unwrap_err();
        assert_eq!(e.code, Some(codes::PKT_E_MIN_FONT));
        assert!(
            e.message.starts_with("label 9.4074 < floor 18.8148"),
            "{}",
            e.message
        );
    }

    #[test]
    fn the_font_family_is_trimmed_defaulted_and_checked() {
        let with = |family: &str| {
            resolve_packet_theme(&RenderOptions {
                font_family: Some(family.to_owned()),
                ..RenderOptions::default()
            })
        };
        assert_eq!(
            with("  Inter, sans-serif ").unwrap().font_family,
            "Inter, sans-serif"
        );
        assert_eq!(with("  ").unwrap().font_family, DEFAULT_FONT);
        for bad in ["a;b", "a{b", "a}b", "a<b", "a>b"] {
            assert_eq!(
                with(bad).unwrap_err().message,
                "Invalid fontFamily: contains CSS/XML metacharacters",
                "{bad}"
            );
        }
    }
}
