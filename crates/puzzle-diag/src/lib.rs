//! Diagnostic types and the error code list.

use std::path::{Component, Path, PathBuf};

pub mod codes;

/// A path as Puzzle shows it: components joined by `/` on every OS, so that
/// output and golden files do not depend on the platform.
pub fn slash_path(path: &Path) -> String {
    let mut out = String::new();
    for component in path.components() {
        match component {
            Component::RootDir => out.push('/'),
            other => {
                if !out.is_empty() && !out.ends_with('/') {
                    out.push('/');
                }
                out.push_str(&other.as_os_str().to_string_lossy());
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
}

/// A source position. `line` and `column` start at 1.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Span {
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub span: Option<Span>,
    pub hint: Option<String>,
}

impl Diagnostic {
    /// An error. The severity follows the code: `W_*` codes are warnings.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        let severity = if code.starts_with("W_") {
            Severity::Warning
        } else {
            Severity::Error
        };
        Self {
            code,
            severity,
            message: message.into(),
            span: None,
            hint: None,
        }
    }

    #[must_use]
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagnostics(Vec<Diagnostic>);

impl Diagnostics {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(diagnostic);
    }

    pub fn extend(&mut self, other: Diagnostics) {
        self.0.extend(other.0);
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Diagnostic> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn has_errors(&self) -> bool {
        self.0.iter().any(|d| d.severity == Severity::Error)
    }
}

impl From<Diagnostic> for Diagnostics {
    fn from(diagnostic: Diagnostic) -> Self {
        Self(vec![diagnostic])
    }
}

impl FromIterator<Diagnostic> for Diagnostics {
    fn from_iter<I: IntoIterator<Item = Diagnostic>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl IntoIterator for Diagnostics {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Diagnostics {
    type Item = &'a Diagnostic;
    type IntoIter = std::slice::Iter<'a, Diagnostic>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_path_joins_components_with_a_slash() {
        let relative: PathBuf = ["config", "profiles", "a.toml"].iter().collect();
        assert_eq!(slash_path(&relative), "config/profiles/a.toml");
        assert_eq!(slash_path(Path::new("config/x\\y.toml")), {
            // `\` separates components only on Windows.
            if cfg!(windows) {
                "config/x/y.toml"
            } else {
                "config/x\\y.toml"
            }
        });
        assert_eq!(slash_path(Path::new("a/./b/")), "a/b");
        assert_eq!(slash_path(Path::new("")), "");
    }

    #[cfg(windows)]
    #[test]
    fn slash_path_keeps_the_drive() {
        assert_eq!(slash_path(Path::new(r"C:\work\a.md")), "C:/work/a.md");
    }

    #[cfg(unix)]
    #[test]
    fn slash_path_keeps_the_root() {
        assert_eq!(slash_path(Path::new("/work/a.md")), "/work/a.md");
    }
}
