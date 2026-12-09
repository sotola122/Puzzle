//! Theme resolution, embedded bundled themes and the values passed to templates.
//!
//! A theme is a directory of files (see `themes/blueprint/`). The bundled theme is embedded in
//! the binary. [`TemplateInputs`] is the set of variables the Typst template receives; it is
//! owned here because both the PDF and the HTML back ends use it.

mod inputs;
mod theme;
mod tokens;

pub use inputs::{Revision, Roots, TemplateInputs};
pub use theme::{Theme, builtin_ids, resolve};
pub use tokens::{ColorTokens, FontFamilies, PageTokens, ParseRgbError, Rgb, Tokens};
