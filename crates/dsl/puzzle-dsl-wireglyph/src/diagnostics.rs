// Ported from Wireglyph (not publicly available) src/diagnostics.ts, src/errors.ts (MIT, Copyright (c) sotola122)
//
//! Diagnostic codes and the conversion of Wireglyph findings to Puzzle
//! diagnostics.
//!
//! Every finding keeps the code and message of the TypeScript library. A
//! failure that the original throws as a plain `Error` (no `diagnostics`, so
//! `code: null` in the goldens) becomes `E_DSL_RENDER` with the original text.

use puzzle_diag::{Diagnostic, Diagnostics};
use puzzle_dsl_core::{diagnostic, diagnostic_at};

use crate::ast::PacketDslDiagnostic;

/// The codes this crate reports (`DiagnosticCodes` plus the codes that
/// `WireglyphError` carries).
pub mod codes {
    /// Invalid or unsupported diagram renderer.
    pub const PKT_E301: &str = "PKT_E301";
    /// Required key is missing.
    pub const PKT_E302: &str = "PKT_E302";
    /// Field byte ranges overlap.
    pub const PKT_E303: &str = "PKT_E303";
    /// Gap between consecutive field byte ranges.
    pub const PKT_E304: &str = "PKT_E304";
    /// Invalid or malformed detail panel range, or detail placement.
    pub const PKT_E305: &str = "PKT_E305";
    /// Line group too large for one line (a warning in the validator).
    pub const PKT_E306: &str = "PKT_E306";
    /// SVG-forbidden content in labels or values (never reported by Wireglyph 0.1.2).
    pub const PKT_E307: &str = "PKT_E307";
    /// Byte range, wrap or ruler could not be parsed.
    pub const PKT_E308: &str = "PKT_E308";
    /// Referenced preset does not exist (never reported by Wireglyph 0.1.2).
    pub const PKT_E309: &str = "PKT_E309";
    /// Invalid semantic role.
    pub const PKT_E310: &str = "PKT_E310";
    /// Invalid `bitsView`.
    pub const PKT_E311: &str = "PKT_E311";
    /// Invalid `connector`.
    pub const PKT_E312: &str = "PKT_E312";
    /// Unknown key in a field's children.
    pub const PKT_E313: &str = "PKT_E313";
    /// Bit index outside 0-7.
    pub const PKT_E314: &str = "PKT_E314";
    /// Byte index below 1 in a bit range.
    pub const PKT_E315: &str = "PKT_E315";
    /// Malformed bit range (start after end).
    pub const PKT_E316: &str = "PKT_E316";
    /// Bit range outside its field.
    pub const PKT_E317: &str = "PKT_E317";

    /// Text truncated (never reported by Wireglyph 0.1.2).
    pub const PKT_W201: &str = "PKT_W201";
    /// Label longer than 30 characters, or a non-standard preset name.
    pub const PKT_W202: &str = "PKT_W202";
    /// High field density (never reported by Wireglyph 0.1.2).
    pub const PKT_W203: &str = "PKT_W203";
    /// Wrap omitted for a wide diagram (never reported by Wireglyph 0.1.2).
    pub const PKT_W204: &str = "PKT_W204";
    /// Custom presets are ignored.
    pub const PKT_W205: &str = "PKT_W205";

    /// The label font would print below the minimum size.
    pub const PKT_E_MIN_FONT: &str = "PKT_E_MIN_FONT";

    /// A register map field line does not parse.
    pub const WG_E_REGISTER_FIELD: &str = "WG_E_REGISTER_FIELD";
    /// A register map bit range lies outside the register width.
    pub const WG_E_REGISTER_RANGE: &str = "WG_E_REGISTER_RANGE";
    /// The register width is not a positive integer.
    pub const WG_E_REGISTER_WIDTH: &str = "WG_E_REGISTER_WIDTH";
    /// A register map without fields.
    pub const WG_E_REGISTER_EMPTY: &str = "WG_E_REGISTER_EMPTY";
    /// A memory map region line does not parse.
    pub const WG_E_MEMORY_REGION: &str = "WG_E_MEMORY_REGION";
    /// A memory map address range is empty or not finite.
    pub const WG_E_MEMORY_RANGE: &str = "WG_E_MEMORY_RANGE";
    /// The memory map column count is not a positive integer.
    pub const WG_E_MEMORY_COLS: &str = "WG_E_MEMORY_COLS";
    /// A memory map without regions.
    pub const WG_E_MEMORY_EMPTY: &str = "WG_E_MEMORY_EMPTY";

    /// The width of a DIP switch table is not an integer from 1 to 12.
    pub const WG_E_DIPSW_WIDTH: &str = "WG_E_DIPSW_WIDTH";
    /// A DIP switch `switch:` range does not parse, mixes prefixes or does not match the width.
    pub const WG_E_DIPSW_SWITCH: &str = "WG_E_DIPSW_SWITCH";
    /// A DIP switch `columns:` line is not three non-empty names.
    pub const WG_E_DIPSW_COLUMNS: &str = "WG_E_DIPSW_COLUMNS";
    /// A DIP switch pattern row does not parse, or has the wrong number of digits.
    pub const WG_E_DIPSW_PATTERN: &str = "WG_E_DIPSW_PATTERN";
    /// A DIP switch line that is neither a directive nor a pattern row.
    pub const WG_E_DIPSW_LINE: &str = "WG_E_DIPSW_LINE";
    /// A DIP switch table without rows.
    pub const WG_E_DIPSW_EMPTY: &str = "WG_E_DIPSW_EMPTY";
    /// The switch columns leave no room for the labels.
    pub const WG_E_DIPSW_TOO_WIDE: &str = "WG_E_DIPSW_TOO_WIDE";
    /// A text box too narrow for one glyph (DIP switch tables).
    pub const PKT_E_TEXT_WIDTH: &str = "PKT_E_TEXT_WIDTH";
}

/// A failure of the parsers, layout or renderers: the `code` and `message` of
/// a `WireglyphError` diagnostic, or just a message for a plain `Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireglyphError {
    pub code: Option<&'static str>,
    pub message: String,
    /// 1-based line inside the description, when the original reports one.
    pub line: Option<u32>,
}

impl WireglyphError {
    /// A plain `Error`: `code: null` in the goldens, `E_DSL_RENDER` here.
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
            line: None,
        }
    }

    /// A `WireglyphError` with one diagnostic.
    pub fn coded(code: &'static str, message: impl Into<String>, line: Option<u32>) -> Self {
        Self {
            code: Some(code),
            message: message.into(),
            line,
        }
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        let code = self.code.unwrap_or(puzzle_diag::codes::E_DSL_RENDER);
        match self.line {
            Some(line) => diagnostic_at(code, self.message, line, 0),
            None => diagnostic(code, self.message),
        }
    }
}

impl From<WireglyphError> for Diagnostics {
    fn from(error: WireglyphError) -> Self {
        error.into_diagnostic().into()
    }
}

impl std::fmt::Display for WireglyphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.code {
            Some(code) => write!(f, "[{code}] {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for WireglyphError {}

/// `toDiagnostics`: a finding as a Puzzle diagnostic. The line becomes a
/// relative span (column unknown), the source excerpt the hint.
pub fn to_diagnostic(item: &PacketDslDiagnostic) -> Diagnostic {
    let mut d = diagnostic_at(item.code, item.message.clone(), item.line, 0);
    d.severity = item.severity;
    d.hint.clone_from(&item.source_excerpt);
    d
}

/// All findings, in order, as Puzzle diagnostics.
pub fn to_diagnostics(items: &[PacketDslDiagnostic]) -> Diagnostics {
    items.iter().map(to_diagnostic).collect()
}
