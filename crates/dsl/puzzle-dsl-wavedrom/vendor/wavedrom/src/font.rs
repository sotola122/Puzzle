// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (wavedrom/src/font.rs, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn); Puzzle changes in the design document.
/// Units per em of the advance tables.
const UNITS_PER_EM: u32 = 2048;

/// Helvetica advances of U+0000..U+007F from the upstream skin (2048 units per em).
const ADVANCE_LUT: [u16; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 569, 569, 0, 0, 569, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 569, 569, 727, 1139, 1139, 1821, 1366, 391, 682, 682, 797, 1196, 569, 682, 569, 569,
    1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 569, 569, 1196, 1196, 1196, 1139,
    2079, 1366, 1366, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1024, 1366, 1139, 1706, 1479, 1593,
    1366, 1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 569, 569, 569, 961, 1139,
    682, 1139, 1139, 1024, 1139, 1139, 569, 1139, 1139, 455, 455, 1024, 455, 1706, 1139, 1139,
    1139, 1139, 682, 1024, 569, 1139, 1024, 1479, 1024, 1024, 1024, 684, 532, 684, 1196, 0,
];

/// Factor on the Helvetica advances. Inter measures 1.046 times Helvetica over mixed ASCII text; the
/// rounding up covers Noto Sans CJK's Latin glyphs too.
const ASCII_SCALE: f64 = 1.05;

/// Advance of a narrow non-ASCII character (Latin-1, Greek, Cyrillic, symbols): 0.6 em.
const NARROW_OTHER: u32 = 1229;
/// Advance of a half-width katakana: 0.5 em.
const HALF_WIDTH: u32 = 1024;

/// The font the SVG writer measures text for: a CSS `font-family` list that goes into the SVG and
/// a width rule that does not read any font file.
///
/// Width rule: ASCII uses the upstream Helvetica table scaled by `ASCII_SCALE`; East Asian wide and
/// full-width characters (kanji, kana, Hangul, CJK punctuation, full-width forms, emoji) are exactly
/// 1 em; half-width katakana 0.5 em; combining marks and zero-width characters 0; every other
/// character 0.6 em.
#[derive(Debug, Clone)]
pub struct Font {
    family: String,
}

impl Default for Font {
    fn default() -> Self {
        Font::new("Helvetica")
    }
}

impl Font {
    /// A font with the given CSS `font-family` value.
    pub fn new(family: impl Into<String>) -> Self {
        Font {
            family: family.into(),
        }
    }

    /// The CSS `font-family` value that is written into the SVG.
    pub fn get_font_family_name(&self) -> &str {
        &self.family
    }

    /// Advance of `c` in 1/2048 em.
    fn advance_units(c: char) -> f64 {
        let code = c as u32;
        if code < 0x80 {
            f64::from(ADVANCE_LUT[code as usize]) * ASCII_SCALE
        } else if is_zero_width(code) {
            0.0
        } else if is_wide(code) {
            f64::from(UNITS_PER_EM)
        } else if (0xFF61..=0xFF9F).contains(&code) {
            f64::from(HALF_WIDTH)
        } else {
            f64::from(NARROW_OTHER)
        }
    }

    /// The width of `s` in pixels at `font_size`, rounded up. No letter spacing.
    pub fn get_text_width(&self, s: &str, font_size: u32) -> u32 {
        let units: f64 = s.chars().map(Self::advance_units).sum();
        (units * f64::from(font_size) / f64::from(UNITS_PER_EM)).ceil() as u32
    }
}

fn is_zero_width(code: u32) -> bool {
    matches!(code,
        0x0300..=0x036F | 0x200B..=0x200F | 0x2060 | 0xFE00..=0xFE0F | 0xFEFF)
}

fn is_wide(code: u32) -> bool {
    matches!(code,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD)
}
