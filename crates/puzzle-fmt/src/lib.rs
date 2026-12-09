//! Markdown formatting, section numbers and paragraph number removal.
//!
//! [`format`] runs `dprint-plugin-markdown` and then fixes list markers,
//! ordered-list numbers and section numbers. [`unnumber`] removes paragraph
//! numbers. Both are pure functions from text to text.

mod edit;
mod lists;
#[cfg(test)]
mod model_check;
mod number;
mod numbering;
mod paragraphs;
#[cfg(kani)]
mod proofs;
mod scan;
mod sections;

use std::fmt;

use dprint_plugin_markdown::configuration::{
    Configuration, ConfigurationBuilder, ListUnorderedMarker, TextWrap,
};
use dprint_plugin_markdown::{ArenaPool, format_text};
use edit::{Edit, apply};
use scan::Scan;
pub use sections::{CounterOverflow, SectionCounters, SectionEffect};

/// The marker of unordered list items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarker {
    /// `-`
    Dash,
    /// `*`
    Star,
    /// `+`
    Plus,
}

/// How section numbers are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberStyle {
    /// `1.2.`
    Dotted,
    /// `1.2`
    Plain,
}

/// What `format` does to the section numbers of headings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberMode {
    /// Leave the numbers as written.
    Keep,
    /// Number the headings within the depth, replacing numbers already there.
    Add,
    /// Remove the numbers of all H2-H6 headings, then number those within the depth.
    Update,
    /// Remove the numbers of all H2-H6 headings.
    Remove,
}

/// Settings of [`format`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatConfig {
    pub list_marker: ListMarker,
    /// Levels numbered, counted from H2 (1 is H2 only). Clamped to 1-5.
    pub numbering_depth: u8,
    pub numbering_style: NumberStyle,
}

impl Default for FormatConfig {
    fn default() -> Self {
        Self {
            list_marker: ListMarker::Dash,
            numbering_depth: 4,
            numbering_style: NumberStyle::Dotted,
        }
    }
}

/// The text could not be formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(String);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

/// Formats Markdown. The text is returned unchanged when it cannot be formatted;
/// use [`try_format`] to see why.
pub fn format(text: &str, config: &FormatConfig, numbers: NumberMode) -> String {
    try_format(text, config, numbers).unwrap_or_else(|_| text.to_owned())
}

/// Formats Markdown with `dprint-plugin-markdown` (line breaks kept), then
/// applies the list marker, ordered-list numbering and section numbering.
/// Code blocks, front matter and HTML blocks are left as written, and the
/// output uses LF line breaks.
pub fn try_format(
    text: &str,
    config: &FormatConfig,
    numbers: NumberMode,
) -> Result<String, FormatError> {
    let source = text.replace("\r\n", "\n");
    let formatted = run_dprint(&source, config.list_marker)?;
    if formatted.is_empty() {
        return Ok(formatted);
    }
    let Some(scan) = Scan::new(&formatted) else {
        return Ok(formatted);
    };
    let mut edits: Vec<Edit> = Vec::new();
    lists::plus_markers(&scan, config.list_marker, &mut edits);
    lists::ordered_numbers(&scan, &mut edits);
    let mut pass = sections::Pass::from_scan(
        &scan,
        numbers,
        config.numbering_depth,
        config.numbering_style,
        &[],
    );
    pass.advance(&formatted, &mut SectionCounters::default())
        .map_err(|e| FormatError(e.to_string()))?;
    edits.extend(pass.into_edits());
    Ok(apply(&formatted, edits))
}

/// Numbering of the sections of one formatted text that stops at each of its
/// includes. [`number_sections`] is the same with a callback; a pass lets the
/// caller number the included files on a stack of its own instead.
///
/// ```text
/// let mut pass = SectionPass::new(text, &config, mode, &lines);
/// while let Some(i) = pass.advance(text, &mut counters)? {
///     // number the file that include `i` names, advancing `counters`
/// }
/// let numbered = pass.finish(text);
/// ```
#[derive(Debug)]
pub struct SectionPass(sections::Pass);

impl SectionPass {
    /// A pass over `text`, which is formatted already (see [`try_format`]; the
    /// text must use LF line breaks). `includes` holds the 1-based lines of its
    /// `[include]` lines, in increasing order. [`NumberMode::Keep`] numbers
    /// nothing and stops at no include.
    #[must_use]
    pub fn new(text: &str, config: &FormatConfig, mode: NumberMode, includes: &[usize]) -> Self {
        Self(sections::Pass::new(
            text,
            mode,
            config.numbering_depth,
            config.numbering_style,
            includes,
        ))
    }

    /// Numbers `text` (the text the pass was made from) up to the next include,
    /// before the first heading below it or after the last heading, and returns
    /// its index in `includes`; `None` when the text is done. `counters` must
    /// carry what the included text numbered when this is called again.
    ///
    /// # Errors
    ///
    /// [`CounterOverflow`] when a section number would pass `u32::MAX`; the
    /// document cannot be numbered then.
    pub fn advance(
        &mut self,
        text: &str,
        counters: &mut SectionCounters,
    ) -> Result<Option<usize>, CounterOverflow> {
        self.0.advance(text, counters)
    }

    /// Notes that the file of the include `advance` last stopped at has been
    /// numbered, with `effect` as what it did to the counters. Call it after
    /// each include if [`effect`](Self::effect) is wanted; it is how the effect
    /// of this text learns what the included files do to the counters before a
    /// heading resets them.
    pub fn included(&mut self, effect: &SectionEffect) {
        self.0.included(effect);
    }

    /// What numbering this text did to the counters, once
    /// [`advance`](Self::advance) has returned `None`: `exit` are the counters
    /// it left.
    #[must_use]
    pub fn effect(&self, exit: &SectionCounters) -> SectionEffect {
        self.0.effect(exit)
    }

    /// The numbered text, once [`advance`](Self::advance) has returned `None`.
    #[must_use]
    pub fn finish(self, text: &str) -> String {
        apply(text, self.0.into_edits())
    }
}

/// Numbers the sections of `text`, which is formatted already (see
/// [`try_format`]; the text must use LF line breaks), starting from `counters`
/// and leaving them as they stand after its last heading. A document in several
/// files is numbered file by file in the order of the assembled document, with
/// the same counters.
///
/// `includes` holds the 1-based lines of the `[include]` lines of `text`, in
/// increasing order. When numbering reaches one, that is before the first heading
/// below it (or after the last heading, for the includes at the end),
/// `at_include` is called with its index in `includes` and the counters, to
/// number the included text with them. [`NumberMode::Keep`] numbers nothing and
/// calls it for none.
///
/// # Errors
///
/// [`CounterOverflow`] when a section number would pass `u32::MAX`, from this
/// text or from `at_include`.
pub fn number_sections(
    text: &str,
    config: &FormatConfig,
    mode: NumberMode,
    counters: &mut SectionCounters,
    includes: &[usize],
    at_include: &mut dyn FnMut(usize, &mut SectionCounters) -> Result<(), CounterOverflow>,
) -> Result<String, CounterOverflow> {
    let mut pass = SectionPass::new(text, config, mode, includes);
    while let Some(i) = pass.advance(text, counters)? {
        at_include(i, counters)?;
    }
    Ok(pass.finish(text))
}

/// Removes paragraph numbers (`1.2.3 text`) from the body paragraphs under H2-H6
/// headings. Everything else, including line breaks, is returned as written.
pub fn unnumber(text: &str) -> String {
    paragraphs::remove(text)
}

fn run_dprint(text: &str, marker: ListMarker) -> Result<String, FormatError> {
    let unordered = match marker {
        ListMarker::Star => ListUnorderedMarker::Asterisks,
        ListMarker::Dash | ListMarker::Plus => ListUnorderedMarker::Dashes,
    };
    let config: Configuration = ConfigurationBuilder::new()
        .text_wrap(TextWrap::Maintain)
        .list_unordered_marker(unordered)
        .table_min_column_width(3)
        .html_skip_format(true)
        .code_block_skip_format(true)
        .code_block_preserve_indentation(true)
        .code_block_preserve_blank_lines(true)
        .build();
    let pool = ArenaPool::default();
    match format_text(text, &config, &pool, |_, _, _| Ok(None)) {
        Ok(Some(formatted)) => Ok(formatted),
        Ok(None) => Ok(text.to_owned()),
        Err(error) => Err(FormatError(error.to_string())),
    }
}
