//! Output verification: the checks the basic design's verification section asks of a built PDF.
//!
//! [`verify`] reads one PDF and answers seven checks: the file exists, `lopdf` parses it, it has
//! at least two pages, it has bookmarks, every font is embedded, `pdf_oxide` extracts the
//! document title, and the extracted text has no replacement character. A failure never stops
//! the caller: each failed check becomes one `E_VERIFY_FAILURE` diagnostic through
//! [`VerifyReport::diagnostics`].
//!
//! [`render_page_png`] rasterises one page with `hayro` for the visual tests.

mod fonts;
mod render;

use std::path::Path;

use lopdf::{Document, Error as PdfError};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use unicode_normalization::UnicodeNormalization;

pub use render::render_page_png;

/// The result of one check. `name` is a stable identifier (see the design document's table);
/// the CLI prints it and the tests look a check up by it. `detail` is English and carries
/// everything a reader needs, including paths and font names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

impl Check {
    fn pass(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            ok: true,
            detail: detail.into(),
        }
    }

    fn fail(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            ok: false,
            detail: detail.into(),
        }
    }
}

/// The checks that were run, in order. A check that could not run because an earlier one failed
/// is not included.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerifyReport {
    pub checks: Vec<Check>,
}

impl VerifyReport {
    /// Whether every check passed.
    pub fn ok(&self) -> bool {
        self.checks.iter().all(|check| check.ok)
    }

    /// The failed checks, in order.
    pub fn failed(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|check| !check.ok)
    }

    /// One `E_VERIFY_FAILURE` per failed check, in order. Nothing when every check passed.
    pub fn diagnostics(&self) -> Diagnostics {
        self.failed()
            .map(|check| {
                Diagnostic::new(
                    codes::E_VERIFY_FAILURE,
                    format!("{}: {}", check.name, check.detail),
                )
            })
            .collect()
    }
}

/// Checks the PDF at `pdf`, looking for the document title `title` in its extracted text.
pub fn verify(pdf: &Path, title: &str) -> VerifyReport {
    let mut checks = Vec::new();

    match std::fs::metadata(pdf) {
        Ok(metadata) if metadata.is_file() => {
            checks.push(Check::pass("file", format!("{} bytes", metadata.len())));
        }
        Ok(_) => {
            checks.push(Check::fail(
                "file",
                format!("not a file: {}", pdf.display()),
            ));
            return VerifyReport { checks };
        }
        Err(error) => {
            let detail = if error.kind() == std::io::ErrorKind::NotFound {
                format!("not found: {}", pdf.display())
            } else {
                format!("cannot read: {}: {error}", pdf.display())
            };
            checks.push(Check::fail("file", detail));
            return VerifyReport { checks };
        }
    }

    let document = match Document::load(pdf) {
        Ok(document) => {
            checks.push(Check::pass("parse", format!("PDF {}", document.version)));
            document
        }
        Err(error) => {
            checks.push(Check::fail("parse", format!("cannot read: {error}")));
            return VerifyReport { checks };
        }
    };

    checks.push(pages_check(&document));
    checks.push(outline_check(&document));
    checks.push(fonts::check(&document));

    let (text, encoding) = text_checks(pdf, title);
    checks.push(text);
    if let Some(encoding) = encoding {
        checks.push(encoding);
    }

    VerifyReport { checks }
}

fn pages_check(document: &Document) -> Check {
    let pages = document.get_pages().len();
    if pages >= 2 {
        Check::pass("pages", format!("{pages} pages"))
    } else {
        Check::fail("pages", format!("{pages} pages, at least 2 required"))
    }
}

fn outline_check(document: &Document) -> Check {
    let outlines = match document
        .catalog()
        .and_then(|catalog| catalog.get(b"Outlines"))
    {
        Ok(outlines) => outlines,
        Err(PdfError::DictKey(_)) => return Check::fail("outline", "no bookmarks"),
        Err(error) => return Check::fail("outline", format!("cannot read the outline: {error}")),
    };
    if outlines.is_null() {
        return Check::fail("outline", "no bookmarks");
    }
    match document.get_toc() {
        Ok(toc) if toc.toc.is_empty() => Check::fail("outline", "no bookmarks"),
        Ok(toc) => Check::pass("outline", format!("{} bookmarks", toc.toc.len())),
        Err(PdfError::NoOutline) => Check::fail("outline", "no bookmarks"),
        Err(error) => Check::fail("outline", format!("cannot read the outline: {error}")),
    }
}

/// The `text` check, plus the `text-encoding` check when there is text to scan.
fn text_checks(pdf: &Path, title: &str) -> (Check, Option<Check>) {
    preserve_unmapped_glyphs();
    let document = match pdf_oxide::PdfDocument::open(pdf) {
        Ok(document) => document,
        Err(error) => {
            return (
                Check::fail("text", format!("text extraction failed: {error}")),
                None,
            );
        }
    };
    let pages = match document.page_count() {
        Ok(pages) => pages,
        Err(error) => {
            return (
                Check::fail("text", format!("text extraction failed: {error}")),
                None,
            );
        }
    };

    let mut text = String::new();
    let mut replacement = None;
    for index in 0..pages {
        let page = match document.extract_text(index) {
            Ok(page) => page,
            Err(error) => {
                return (
                    Check::fail(
                        "text",
                        format!("text extraction failed on page {}: {error}", index + 1),
                    ),
                    None,
                );
            }
        };
        if replacement.is_none() && page.contains('\u{fffd}') {
            replacement = Some(index + 1);
        }
        text.push_str(&page);
        text.push('\n');
    }

    let wanted = skeleton(title);
    let text = if wanted.is_empty() {
        Check::fail("text", "title is empty")
    } else if skeleton(&text).contains(wanted.as_str()) {
        Check::pass("text", "title found")
    } else {
        Check::fail(
            "text",
            format!(
                "title {title:?} not found in the extracted text ({} characters)",
                text.chars().count()
            ),
        )
    };

    let encoding = match replacement {
        Some(page) => Check::fail(
            "text-encoding",
            format!("replacement character (U+FFFD) on page {page}"),
        ),
        None => Check::pass("text-encoding", "no U+FFFD"),
    };

    (text, Some(encoding))
}

/// Reduces `text` to the characters that identify it, so that the title is found however the
/// cover broke and spaced it.
///
/// `pdf_oxide` reads each line of a cover title as separate runs: it puts a space at a change of
/// script or font (`Foo検査` becomes `Foo 検査`), starts a new line where Typst wrapped or where a
/// `/` or a full-width parenthesis sits, and drops a hyphen at the end of a run (`a-b-c` becomes
/// `ab-c`; it takes the hyphen for a hyphenation break). None of these is in the PDF's text, so
/// the comparison ignores all of them on both sides: the text is NFKC-normalised (full-width
/// forms become ASCII, so `（` and `(` agree), and every whitespace character and every hyphen is
/// removed. Letters, digits, punctuation and case still have to match.
fn skeleton(text: &str) -> String {
    text.nfkc()
        .filter(|ch| !ch.is_whitespace() && !is_hyphen(*ch))
        .collect()
}

/// Hyphen-minus, soft hyphen, the Unicode hyphens and dashes (U+2010 to U+2015) and the minus
/// sign. The prolonged sound mark `ー` is a letter and is kept.
fn is_hyphen(ch: char) -> bool {
    matches!(ch, '-' | '\u{ad}' | '\u{2010}'..='\u{2015}' | '\u{2212}')
}

/// `pdf_oxide` drops U+FFFD from `extract_text` by default; the encoding check needs them
/// preserved, or it could never fail. The switch is process-global, so it is set once.
fn preserve_unmapped_glyphs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        pdf_oxide::extractors::text::set_preserve_unmapped_glyphs(true);
    });
}

#[cfg(test)]
mod tests {
    use super::skeleton;

    #[test]
    fn whitespace_and_hyphens_do_not_matter() {
        assert_eq!(skeleton(" \n A  B\tC \r\n"), "ABC");
        assert_eq!(skeleton("alpha-beta\u{2010}gamma\u{ad}"), "alphabetagamma");
        assert_eq!(skeleton(""), "");
    }

    #[test]
    fn full_width_forms_equal_their_ascii_form() {
        assert_eq!(skeleton("（A\u{3000}／\u{ff22}）"), "(A/B)");
    }

    #[test]
    fn letters_digits_case_and_the_prolonged_sound_mark_stay() {
        assert_eq!(skeleton("Aa1 ー"), "Aa1ー");
    }
}
