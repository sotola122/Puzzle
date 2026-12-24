//! Reads a workspace: `build-targets.toml`, `config/build-profile.toml`
//! (version 2) and the per-target overlays. Also converts version 1 workspaces
//! ([`migrate`]), describes the files as JSON Schema ([`schema`]), edits the
//! profile in place ([`set_theme`]) and lists the files `puzzle init` writes
//! ([`init_files`]).
//!
//! The optional pieces of the profile (`[format]`, `[lint]`, ...) are read and
//! checked here so that a bad value fails at load time, even when the command
//! at hand does not use them.

mod dotenv;
mod edit;
mod init;
mod load;
mod migrate;
mod profile;
mod schema;
mod targets;

use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Span};

pub use edit::{ComponentEdit, set_components, set_theme};
pub use init::{add_target, check_target_name, init_document_files, init_files};
pub use load::{Env, FormatSettings, LintSettings, ReviewSettings, Target, Workspace, load};
pub use migrate::{Migration, migrate};
pub use profile::{
    ALERT_STYLES, AlertSettings, BreakMode, CAPTION_POSITIONS, CAPTION_STYLES, CODE_STYLES,
    CaptionSettings, CodeSettings, Cover, Document, Dsl, Fonts, ForbidRule, Format, HEADING_STYLES,
    HeadingSettings, Html, LIST_STYLES, Lint, LintOverride, LintPreset, LintSeverity, ListMarker,
    ListSettings, Numbering, NumberingStyle, PROFILE_VERSION, PacketFontSizes, PacketSettings,
    PacketWidth, Pdf, PdfStandard, Preview, Profile, QUOTE_STYLES, QuoteSettings, REVIEW_DIR,
    Review, RuleSetting, TABLE_STYLES, TableSettings, Tables, ThemeSelection, Toc, Tools, Verify,
};
pub use schema::{SchemaKind, schema};

/// 1-based line and column (in characters) of a byte offset.
fn line_column(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (line as u32, column as u32)
}

/// A diagnostic for a TOML error, positioned when the error has a span.
pub(crate) fn toml_diagnostic(
    path: &Path,
    text: &str,
    error: &toml::de::Error,
    code: &'static str,
) -> Diagnostics {
    let mut d = Diagnostic::new(code, error.message().trim().to_owned());
    d = if let Some(span) = error.span() {
        let (line, column) = line_column(text, span.start);
        d.with_span(Span {
            file: path.to_path_buf(),
            line,
            column,
        })
    } else {
        let message = format!("{}: {}", path.display(), d.message);
        Diagnostic { message, ..d }
    };
    d.into()
}

/// Checks that `text` is well-formed TOML and returns it as a table.
pub(crate) fn parse_table(path: &Path, text: &str) -> Result<toml::Table, Diagnostics> {
    toml::from_str::<toml::Table>(text)
        .map_err(|e| toml_diagnostic(path, text, &e, puzzle_diag::codes::E_CONFIG_PARSE))
}

/// Lexically resolves `.` and `..` without touching the file system.
pub(crate) fn normalize_lexically(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_and_column_are_one_based_in_characters() {
        let text = "ab\nあいう = 1\n";
        assert_eq!(line_column(text, 0), (1, 1));
        assert_eq!(line_column(text, 3), (2, 1));
        assert_eq!(line_column(text, 3 + "あい".len()), (2, 3));
    }
}
