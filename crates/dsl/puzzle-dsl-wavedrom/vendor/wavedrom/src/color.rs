// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (wavedrom/src/color.rs, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn); Puzzle changes in the design document.
use std::fmt::Display;

/// A Red, Green, Blue colour that is written as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    pub const WHITE: Self = Color {
        red: 0xFF,
        green: 0xFF,
        blue: 0xFF,
    };
    pub const BLACK: Self = Color {
        red: 0x0,
        green: 0x0,
        blue: 0x0,
    };
}

impl Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}
