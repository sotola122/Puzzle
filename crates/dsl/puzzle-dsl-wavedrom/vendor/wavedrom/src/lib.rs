// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (`wavedrom/src`, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn). See the LICENSE files next to `src/`.
// Puzzle changes: compiled as a module of `puzzle-dsl-wavedrom` (`crate::` paths point into this module), no
// register figures, no skins, no ttf-parser, CJK-aware text widths, hex colours only, `id` prefixes, font stack
// from `Options`.
//! The vendored WaveDrom signal renderer.

mod color;
mod escape;
mod font;

#[macro_use]
mod options;

pub mod signal;
pub mod wavejson;

pub use color::Color;
pub use font::Font;

use self::signal::SignalFigure;

define_options! {
    Options,

    PartialOptions {
        background: Option<Color> => Some(Color::WHITE),
        padding: FigurePadding[PartialFigurePadding],
        spacing: FigureSpacing[PartialFigureSpacing],
        header: HeaderOptions[PartialHeaderOptions],
        footer: FooterOptions[PartialFooterOptions],

        signal: signal::options::SignalOptions[signal::options::PartialSignalOptions],

        backgrounds: [Color; 8] => [
                Color { red: 0xFF, green: 0xFF, blue: 0xFF },
                Color { red: 0xF7, green: 0xF7, blue: 0xA1 },
                Color { red: 0xF9, green: 0xD4, blue: 0x9F },
                Color { red: 0xAD, green: 0xDE, blue: 0xFF },
                Color { red: 0xAC, green: 0xD5, blue: 0xB6 },
                Color { red: 0xA4, green: 0xAB, blue: 0xE1 },
                Color { red: 0xE8, green: 0xA8, blue: 0xF0 },
                Color { red: 0xFB, green: 0xDA, blue: 0xDA },
        ],

        undefined_background: Option<Color> => None,

        font: Font => Font::default(),
        id_prefix: String => String::new(),
    }
}

define_options! {
    FigurePadding,

    PartialFigurePadding {
        figure_top: u32 => 5,
        figure_bottom: u32 => 5,
        figure_left: u32 => 6,
        figure_right: u32 => 8,

        schema_top: u32 => 8,
        schema_bottom: u32 => 8,
    }
}

define_options! {
    FigureSpacing,

    PartialFigureSpacing {
        textbox_to_schema: u32 => 10,
        groupbox_to_textbox: u32 => 8,
        line_to_line: u32 => 10,
    }
}

define_options! {
    HeaderOptions,

    PartialHeaderOptions {
        font_size: u32 => 15,
        height: u32 => 32,
        color: Color => Color::BLACK,

        cycle_marker_height: u32 => 12,
        cycle_marker_fontsize: u32 => 15,
        cycle_marker_color: Color => Color::BLACK,
    }
}

define_options! {
    FooterOptions,

    PartialFooterOptions {
        font_size: u32 => 15,
        height: u32 => 32,
        color: Color => Color::BLACK,

        cycle_marker_height: u32 => 12,
        cycle_marker_fontsize: u32 => 15,
        cycle_marker_color: Color => Color::BLACK,
    }
}

/// A figure that can be rendered.
#[derive(Debug, Clone)]
pub enum Figure {
    /// A digital timing diagram.
    Signal(SignalFigure),
}

impl Options {
    /// An element `id` (or the target of a reference to it) with the configured prefix.
    pub fn id(&self, name: &str) -> String {
        puzzle_dsl_core::svg_id(&self.id_prefix, name)
    }
}
