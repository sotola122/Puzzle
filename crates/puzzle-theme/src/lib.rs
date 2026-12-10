//! Theme resolution, embedded bundled themes and the values passed to templates.
//!
//! A theme is a directory of files (see `themes/blueprint/` and
//! `themes/formal/`). The bundled themes are embedded in the binary; files several of them use
//! (fonts, alert icons, a Typst helper) live once in `themes/_shared/`, and a theme's
//! `shared` list in `theme.toml` mounts them at the same path.
//!
//! Every theme takes the same [`TemplateInputs`], the set of variables the Typst template
//! receives, and the same Markdown, so changing `[theme] id` alone restyles a document.
//! `TemplateInputs` is owned here because both the PDF and the HTML back ends use it.

mod colors;
mod components;
mod inputs;
mod theme;
mod tokens;

pub use colors::{
    ColorRoles, ColorTheme, DARK_CODE_CONTRAST, DarkCode, SyntaxRoles, color_theme_ids,
    resolve_colors,
};
pub use components::{
    AlertStyle, CaptionPosition, CaptionStyle, CodeStyle, ComponentChoice, ComponentStyles,
    HeadingStyle, LineNumbers, ListStyle, QuoteStyle, TableStyle,
};
pub use inputs::{Revision, Roots, TemplateInputs};
pub use theme::{Theme, builtin_ids, resolve};
pub use tokens::{FontFamilies, PageTokens, ParseRgbError, Rgb, Tokens};
