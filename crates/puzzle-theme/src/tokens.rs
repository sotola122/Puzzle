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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColorTokens {
    pub ink: Rgb,
    pub mute: Rgb,
    pub faint: Rgb,
    pub accent: Rgb,
    pub accent2: Rgb,
    pub confidential: Rgb,
}

/// The values of a theme's `theme.toml`.
#[derive(Clone, PartialEq, Debug)]
pub struct Tokens {
    pub name: String,
    pub default_cover: String,
    pub page: PageTokens,
    pub colors: ColorTokens,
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
