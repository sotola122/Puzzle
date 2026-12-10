use std::fmt;
use std::str::FromStr;

/// An sRGB colour. `Display` is `#rrggbb` in lower case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseRgbError(String);

impl fmt::Display for ParseRgbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid colour {:?}: expected #rrggbb", self.0)
    }
}

impl std::error::Error for ParseRgbError {}

impl FromStr for Rgb {
    type Err = ParseRgbError;

    /// Accepts `#rrggbb`, in either case.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ParseRgbError(s.to_string());
        let hex = s.strip_prefix('#').ok_or_else(err)?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err());
        }
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
        Ok(Rgb(channel(0)?, channel(2)?, channel(4)?))
    }
}

impl Rgb {
    /// The relative luminance of the colour: 0 for black, 1 for white.
    pub fn luminance(self) -> f64 {
        let linear = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.0) + 0.7152 * linear(self.1) + 0.0722 * linear(self.2)
    }

    /// The contrast ratio of two colours, 1 to 21.
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The colour `amount` (0 to 1) of the way from `self` to `other`, channel by channel.
    #[must_use]
    pub fn mix(self, other: Rgb, amount: f64) -> Rgb {
        let channel = |from: u8, to: u8| {
            let from = f64::from(from);
            let to = f64::from(to);
            (from + (to - from) * amount).round().clamp(0.0, 255.0) as u8
        };
        Rgb(
            channel(self.0, other.0),
            channel(self.1, other.1),
            channel(self.2, other.2),
        )
    }

    /// `self` lightened towards white by the least amount that gives at least `ratio` contrast
    /// against `ground`; `self` itself when it already does. White is the limit.
    #[must_use]
    pub fn lightened_for(self, ground: Rgb, ratio: f64) -> Rgb {
        const WHITE: Rgb = Rgb(255, 255, 255);
        if self.contrast(ground) >= ratio {
            return self;
        }
        // Contrast against a dark ground grows with the amount of white, so a bisection finds
        // the smallest sufficient amount.
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        for _ in 0..16 {
            let middle = f64::midpoint(low, high);
            if self.mix(WHITE, middle).contrast(ground) >= ratio {
                high = middle;
            } else {
                low = middle;
            }
        }
        self.mix(WHITE, high)
    }
}

/// Font family lists, most preferred first. Every family listed must be available.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FontFamilies {
    pub body: Vec<String>,
    pub heading: Vec<String>,
    pub mono: Vec<String>,
}

impl FontFamilies {
    /// The three lists in order, without duplicates.
    pub fn all(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for name in self.body.iter().chain(&self.heading).chain(&self.mono) {
            if !all.contains(name) {
                all.push(name.clone());
            }
        }
        all
    }
}

/// The body area of a page, in millimetres. Diagram renderers draw to this size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PageTokens {
    pub body_width_mm: f64,
    pub body_height_mm: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tokens {
    pub name: String,
    pub default_cover: String,
    /// The id of the colour theme the design uses unless the profile or the document names one.
    pub default_colors: String,
    pub page: PageTokens,
    pub fonts: FontFamilies,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_round_trip() {
        let c: Rgb = "#2B5797".parse().unwrap();
        assert_eq!(c, Rgb(0x2b, 0x57, 0x97));
        assert_eq!(c.to_string(), "#2b5797");
        for bad in ["2b5797", "#2b579", "#2b57977", "#gggggg", "", "#2b57é"] {
            assert!(bad.parse::<Rgb>().is_err(), "{bad}");
        }
    }

    #[test]
    fn families_are_deduplicated_in_order() {
        let f = FontFamilies {
            body: vec!["A".into(), "B".into()],
            heading: vec!["A".into(), "C".into()],
            mono: vec!["D".into(), "B".into()],
        };
        assert_eq!(f.all(), ["A", "B", "C", "D"]);
    }
}
