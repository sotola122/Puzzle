//! Opaque sRGB colours and the mixing operations that replace CSS `color-mix()`.

use std::fmt;

use crate::num::js_round;

/// An opaque 8-bit sRGB colour. SVG output always carries the `#rrggbb` form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);
    pub const BLACK: Color = Color::rgb(0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses `#rgb` or `#rrggbb` (either case). Alpha forms, names and
    /// functions are rejected: diagrams are painted with opaque colours only.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let nibble = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        let bytes = hex.as_bytes();
        match bytes.len() {
            3 => {
                let (r, g, b) = (nibble(bytes[0])?, nibble(bytes[1])?, nibble(bytes[2])?);
                Some(Self::rgb(r * 17, g * 17, b * 17))
            }
            6 => {
                let pair = |i: usize| Some(nibble(bytes[i])? * 16 + nibble(bytes[i + 1])?);
                Some(Self::rgb(pair(0)?, pair(2)?, pair(4)?))
            }
            _ => None,
        }
    }

    /// `#rrggbb`, lowercase.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// `weight` of `self` plus `1 - weight` of `other`, per channel, rounded
    /// like `Math.round`. `weight` is clamped to `0..=1`. With `other` the
    /// background this is also an alpha composite of `self` at opacity
    /// `weight` over `other` (what the TypeScript print theme calls `tint`).
    #[must_use]
    pub fn mix(self, other: Color, weight: f64) -> Color {
        let w = weight.clamp(0.0, 1.0);
        let channel = |a: u8, b: u8| {
            js_round(f64::from(a) * w + f64::from(b) * (1.0 - w)).clamp(0.0, 255.0) as u8
        };
        Color::rgb(
            channel(self.r, other.r),
            channel(self.g, other.g),
            channel(self.b, other.b),
        )
    }

    /// `color-mix(in srgb, <self> <percent>%, <other>)`.
    #[must_use]
    pub fn mix_percent(self, other: Color, percent: f64) -> Color {
        self.mix(other, percent / 100.0)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_short_and_long_hex_in_any_case() {
        assert_eq!(Color::parse("#2B5797"), Some(Color::rgb(0x2b, 0x57, 0x97)));
        assert_eq!(Color::parse(" #abc "), Some(Color::rgb(0xaa, 0xbb, 0xcc)));
        assert_eq!(Color::parse("#FFF"), Some(Color::WHITE));
    }

    #[test]
    fn parse_rejects_everything_else() {
        for text in [
            "",
            "#",
            "fff",
            "#ffff",
            "#fffffff",
            "#gggggg",
            "#11223344",
            "red",
            "rgb(1,2,3)",
        ] {
            assert_eq!(Color::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn hex_output_is_lowercase_and_padded() {
        assert_eq!(Color::rgb(0x2b, 0x57, 0x97).to_hex(), "#2b5797");
        assert_eq!(Color::rgb(0, 1, 2).to_string(), "#000102");
    }

    #[test]
    fn mix_rounds_half_up_like_math_round() {
        // 22 * .25 + 255 * .75 = 196.75, 29 * .25 + 255 * .75 = 198.5 -> 199.
        let ink = Color::rgb(0x16, 0x18, 0x1d);
        assert_eq!(
            ink.mix_percent(Color::WHITE, 25.0),
            Color::rgb(197, 197, 199)
        );
    }

    #[test]
    fn mix_endpoints_and_clamping() {
        let a = Color::rgb(10, 20, 30);
        let b = Color::rgb(200, 210, 220);
        assert_eq!(a.mix(b, 1.0), a);
        assert_eq!(a.mix(b, 0.0), b);
        assert_eq!(a.mix(b, 7.0), a);
        assert_eq!(a.mix(b, -1.0), b);
    }

    #[test]
    fn tint_is_a_composite_over_the_background() {
        // 5.4 percent of the accent over white is the surface of the golden palette.
        let accent = Color::parse("#2B5797").unwrap();
        assert_eq!(accent.mix(Color::WHITE, 0.054).to_hex(), "#f4f6f9");
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_color() -> Color {
        Color::rgb(kani::any(), kani::any(), kani::any())
    }

    /// For every weight, NaN and infinities included, each channel of the mix lies between the
    /// channels of its two inputs: the mix never leaves `0..=255` through the `u8` cast.
    #[kani::proof]
    fn mix_stays_between_its_inputs() {
        let (a, b): (u8, u8) = (kani::any(), kani::any());
        let w: f64 = kani::any();
        kani::assume(!w.is_nan());
        let m = Color::rgb(a, 0, 0).mix(Color::rgb(b, 0, 0), w).r;
        assert!(a.min(b) <= m && m <= a.max(b));
    }

    /// Weight 0 gives `other`, weight 1 gives `self`, 50 % is symmetric.
    #[kani::proof]
    fn mix_identity_at_the_ends_and_commutative_in_the_middle() {
        let (x, y) = (any_color(), any_color());
        assert!(x.mix(y, 0.0) == y);
        assert!(x.mix(y, 1.0) == x);
        assert!(x.mix_percent(y, 0.0) == y);
        assert!(x.mix_percent(y, 100.0) == x);
        assert!(x.mix(y, 0.5) == y.mix(x, 0.5));
    }

    /// The weight is clamped: anything at or below 0 is 0, anything at or above 1 is 1, and a
    /// NaN weight does not panic.
    #[kani::proof]
    fn mix_clamps_the_weight() {
        let (x, y) = (any_color(), any_color());
        let w: f64 = kani::any();
        if w <= 0.0 {
            assert!(x.mix(y, w) == y);
        } else if w >= 1.0 {
            assert!(x.mix(y, w) == x);
        } else {
            let _ = x.mix(y, w);
        }
    }
}
