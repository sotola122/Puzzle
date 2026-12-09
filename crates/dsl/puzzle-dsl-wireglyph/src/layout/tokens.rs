// Ported from Wireglyph (not publicly available) src/layout/tokens.ts (MIT, Copyright (c) sotola122)
//
//! Layout constants. All lengths are SVG user units of a 1200-unit-wide
//! drawing; font sizes are authored in points and scaled so that one authored
//! point prints as one point when the drawing fills the content width.

/// A4 210 mm minus 15 mm margins on both sides: the library's default content width.
pub const PACKET_A4_BODY_WIDTH_MM: f64 = 180.0;
/// A4 297 mm minus 18 mm margins above and below.
pub const PACKET_A4_BODY_HEIGHT_MM: f64 = 261.0;
pub const PACKET_PT_PER_MM: f64 = 72.0 / 25.4;
pub const PACKET_PRINT_WIDTH_PT: f64 = PACKET_A4_BODY_WIDTH_MM * PACKET_PT_PER_MM;
pub const PACKET_PRINT_HEIGHT_PT: f64 = PACKET_A4_BODY_HEIGHT_MM * PACKET_PT_PER_MM;
/// The smallest printed label size (pt).
pub const PACKET_A4_MIN_LABEL_PT: f64 = 8.0;
/// Width of the drawing in user units; the page maps it onto the content width.
pub const PACKET_LAYOUT_WIDTH: f64 = 1200.0;
/// Multiplies authored sizes so that 1 authored point prints as 1 pt on A4.
pub const PACKET_PRINT_FONT_SCALE: f64 = PACKET_LAYOUT_WIDTH / PACKET_PRINT_WIDTH_PT;

/// `packetSvgFontSize`: an authored size in points as user units, to 4 decimals.
pub fn packet_svg_font_size(authored_pt: f64) -> f64 {
    puzzle_dsl_core::round_to_fixed(authored_pt * PACKET_PRINT_FONT_SCALE, 4)
}

/// `PACKET_SVG_MIN_EMITTED_FONT_SIZE`: the user-unit size that prints as 8 pt on A4.
pub fn packet_svg_min_emitted_font_size() -> f64 {
    packet_svg_font_size(PACKET_A4_MIN_LABEL_PT)
}

/// `packetSvgEmittedFontSize`: a user-unit size with the 8 pt print floor.
pub fn packet_svg_emitted_font_size(authored_svg_units: f64) -> f64 {
    puzzle_dsl_core::round_to_fixed(
        authored_svg_units.max(packet_svg_min_emitted_font_size()),
        4,
    )
}

/// `PACKET_PAGE_BODY_BUDGET_PX`: the height of a default page body in user units.
pub const PACKET_PAGE_BODY_BUDGET_PX: f64 =
    (PACKET_A4_BODY_HEIGHT_MM * PACKET_PT_PER_MM) * PACKET_PRINT_FONT_SCALE;

/// Authored font sizes in points (`svgParityTokens.fonts`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSizes {
    pub title: f64,
    pub meta: f64,
    pub ruler: f64,
    pub label: f64,
    pub size: f64,
    pub value: f64,
    pub detail_title: f64,
    pub detail_body: f64,
    pub detail_stack: f64,
    pub badge: f64,
}

/// `svgParityTokens.fonts`: the values sit just below a 10.5 pt body so an
/// inline diagram does not read as a callout.
pub const DEFAULT_FONTS: FontSizes = FontSizes {
    title: 12.0,
    meta: 8.5,
    ruler: 7.5,
    label: 9.5,
    size: 8.0,
    value: 8.5,
    detail_title: 10.0,
    detail_body: 8.0,
    detail_stack: 8.5,
    badge: 8.0,
};

pub const WIDTH: f64 = PACKET_LAYOUT_WIDTH;
pub const MARGIN_X: f64 = 20.0;
pub const TITLE_HEIGHT: f64 = 42.0;
pub const META_HEIGHT: f64 = 32.0;
pub const RULER_HEIGHT: f64 = 24.0;
pub const WRAP_FIELD_ROW_HEIGHT: f64 = 82.0;
pub const LINE_GROUP_GAP: f64 = 12.0;
pub const DETAIL_GAP: f64 = 48.0;
pub const DETAIL_HEADER_HEIGHT: f64 = 32.0;
pub const DETAIL_PADDING_X: f64 = 14.0;
pub const BORDER_WIDTH: f64 = 1.2;
pub const BORDER_STRONG_WIDTH: f64 = 1.4;
pub const CONNECTOR_STROKE_WIDTH: f64 = 1.2;
pub const CONNECTOR_DOTTED: &str = "6 6";
pub const CONNECTOR_DASHED: &str = "10 6";
/// Descent of text as a fraction of its font size.
pub const TEXT_DESCENT: f64 = 0.25;

/// `detailPanel.badge`.
pub mod badge {
    pub const MIN_HEIGHT: f64 = 16.0;
    pub const PADDING_Y: f64 = 3.0;
}

/// `detailPanel`.
pub mod detail_panel {
    pub const HEADER_PADDING_TOP: f64 = 8.0;
    pub const HEADER_PADDING_BOTTOM: f64 = 8.0;
    pub const BODY_GAP: f64 = 14.0;
    pub const BODY_PADDING_BOTTOM: f64 = 16.0;

    pub mod grid {
        pub const PADDING_TOP: f64 = 7.0;
        pub const PADDING_BOTTOM: f64 = 3.0;
        pub const LINE_HEIGHT: f64 = 2.0;
    }

    pub mod stack {
        pub const PADDING_TOP: f64 = 9.0;
        pub const PADDING_BOTTOM: f64 = 8.5;
        pub const VALUE_LINE_HEIGHT: f64 = 1.6;
    }
}

/// `pageHeader`.
pub mod page_header {
    pub const TOP: f64 = 12.0;
    pub const BODY_GAP: f64 = 16.0;

    pub mod title {
        pub const PADDING_TOP: f64 = 9.0;
        pub const PADDING_BOTTOM: f64 = 14.25;
        pub const LINE_HEIGHT: f64 = 1.25;
    }

    pub mod meta {
        pub const PADDING_TOP: f64 = 11.0;
        pub const PADDING_BOTTOM: f64 = 8.5;
        pub const LINE_HEIGHT: f64 = 1.25;
    }
}

/// `fieldText`.
pub mod field_text {
    pub const PADDING_TOP: f64 = 11.0;
    pub const PADDING_BOTTOM: f64 = 11.75;
    pub const LABEL_LINE_HEIGHT: f64 = 1.4;
    pub const GAP_AFTER_LABEL: f64 = 11.0;
    pub const GAP_AFTER_SIZE: f64 = 10.75;
    pub const DETAIL_BADGE_RESERVE: f64 = 24.0;
}

/// `usableWidth()`.
pub fn usable_width() -> f64 {
    WIDTH - MARGIN_X * 2.0
}

/// `columnWidth(cols)`.
pub fn column_width(cols: f64) -> f64 {
    usable_width() / cols
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_a4_page_scales_points_by_the_print_font_scale() {
        // 180 mm = 510.236... pt, so 1200 / 510.236... = 30480 / 12960 user units per point.
        assert!((PACKET_PRINT_FONT_SCALE - 30480.0 / 12960.0).abs() < 1e-12);
        assert_eq!(packet_svg_font_size(8.0), 18.8148);
        assert_eq!(packet_svg_min_emitted_font_size(), 18.8148);
        assert_eq!(packet_svg_emitted_font_size(10.0), 18.8148);
        assert_eq!(packet_svg_emitted_font_size(2.0), 18.8148);
        assert_eq!(packet_svg_emitted_font_size(30.0), 30.0);
        assert!((PACKET_PAGE_BODY_BUDGET_PX - 1740.0).abs() < 1e-9);
        assert_eq!(usable_width(), 1160.0);
        assert_eq!(column_width(8.0), 145.0);
    }
}
