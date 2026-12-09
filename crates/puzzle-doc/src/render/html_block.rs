//! Transform 7 on blocks: raw HTML blocks and `html` fences.

use std::sync::LazyLock;

use puzzle_diag::codes;
use regex::Regex;
use weavon_ast::{Block, Inline, Pandoc, Table};
use weavon_core::{Context, FormatSpec, Reader, ReaderOptions, Sources};

use super::Ctx;
use super::table::Directive;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| crate::static_regex(r"(?s)<!--.*?-->"));
static FIRST_TAG: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r"<([A-Za-z][A-Za-z0-9-]*)"));

fn read_html(text: &str) -> Result<Pandoc, weavon_core::Error> {
    let spec = FormatSpec::parse("html");
    let Some(Reader::Text(reader)) = weavon_html_reader::reader(&spec.name) else {
        unreachable!("weavon-html-reader reads html");
    };
    let mut options = ReaderOptions::default();
    options.extensions = spec.extensions()?;
    reader.read(&Sources::from_text(text), &options, &mut Context::pure())
}

fn images_only(inlines: &[Inline]) -> bool {
    inlines.iter().any(|i| matches!(i, Inline::Image(_)))
        && inlines
            .iter()
            .all(|i| matches!(i, Inline::Image(_) | Inline::Space | Inline::SoftBreak))
}

/// The HTML tag a block came from, for the message.
fn tag_name(b: &Block, source: &str) -> String {
    let named = match b {
        Block::Div(_) => Some("div".to_string()),
        Block::Header(h) => Some(format!("h{}", h.0)),
        Block::BulletList(_) => Some("ul".to_string()),
        Block::OrderedList(_) => Some("ol".to_string()),
        Block::DefinitionList(_) => Some("dl".to_string()),
        Block::CodeBlock(_) => Some("pre".to_string()),
        Block::BlockQuote(_) => Some("blockquote".to_string()),
        Block::HorizontalRule => Some("hr".to_string()),
        Block::Figure(_) => Some("figure".to_string()),
        Block::Table(_) => Some("table".to_string()),
        _ => None,
    };
    named
        .or_else(|| {
            FIRST_TAG
                .captures(source)
                .map(|c| c[1].to_ascii_lowercase())
        })
        .unwrap_or_else(|| "p".to_string())
}

impl Ctx<'_> {
    fn unsupported_html(&mut self, tag: &str, source: &str) {
        self.report(
            codes::E_DOC_HTML_UNSUPPORTED,
            format!("unsupported HTML block: <{tag}>"),
            Some(source),
        );
    }

    /// Converts raw HTML. Only tables and images are accepted; comments are dropped.
    pub(super) fn html_block(
        &mut self,
        text: &str,
        mut directive: Option<Directive>,
    ) -> Vec<Block> {
        let stripped = COMMENT.replace_all(text, "");
        if stripped.trim().is_empty() {
            return Vec::new();
        }
        let doc = match read_html(&stripped) {
            Ok(d) => d,
            Err(e) => {
                self.report(
                    codes::E_DOC_PARSE,
                    format!("cannot read the HTML block: {e}"),
                    Some(text),
                );
                return Vec::new();
            }
        };
        let mut out = Vec::new();
        for b in doc.blocks {
            match b {
                Block::Table(t) => {
                    if self.cells_are_inline(&t, text) {
                        out.extend(self.table(*t, directive.take()));
                    }
                }
                Block::Para(inl) | Block::Plain(inl) if images_only(&inl) => {
                    let images = inl
                        .into_iter()
                        .filter(|i| matches!(i, Inline::Image(_)))
                        .collect();
                    out.push(Block::Para(images));
                }
                other => {
                    // One error for the whole block.
                    let tag = tag_name(&other, text);
                    self.unsupported_html(&tag, text);
                    return Vec::new();
                }
            }
        }
        out
    }

    /// A table cell may hold `Plain` and `Para` only.
    fn cells_are_inline(&mut self, t: &Table, source: &str) -> bool {
        let rows = t
            .head
            .rows
            .iter()
            .chain(t.bodies.iter().flat_map(|b| b.head.iter().chain(&b.body)))
            .chain(&t.foot.rows);
        for cell in rows.flat_map(|r| &r.cells) {
            if let Some(bad) = cell
                .content
                .iter()
                .find(|b| !matches!(b, Block::Plain(_) | Block::Para(_)))
            {
                let tag = tag_name(bad, source);
                self.unsupported_html(&tag, source);
                return false;
            }
        }
        true
    }
}
