//! Transform 5: fences are replaced by what the renderers made of them.

use puzzle_diag::{Diagnostic, codes};
use weavon_ast::{Attr, Block, Text};

use super::table::Directive;
use super::{Ctx, classes};
use crate::document::{FenceOutput, Format};
use crate::emit::{self, raw_block};
use crate::read::{FENCE_ATTR, language as read_language};

/// The language of a code block, in the spelling Typst's `raw` knows.
fn language(attr: &Attr) -> Option<String> {
    read_language(attr).map(|l| match l.to_ascii_lowercase().as_str() {
        "c++" => "cpp".to_string(),
        "c#" => "csharp".to_string(),
        other => other.to_string(),
    })
}

impl Ctx<'_> {
    pub(super) fn code_block(
        &mut self,
        c: (Attr, Text),
        directive: Option<Directive>,
    ) -> Vec<Block> {
        let (attr, text) = c;
        let number = attr.get(FENCE_ATTR).and_then(|n| n.parse::<usize>().ok());
        let Some(number) = number else {
            // An `html` fence is raw HTML; any other code block stays code.
            return if attr.has_class("html") {
                self.html_block(&text, directive)
            } else {
                vec![self.plain_code(&attr, &text)]
            };
        };
        match self.outs.get(number) {
            None | Some(FenceOutput::Code) => vec![self.plain_code(&attr, &text)],
            Some(FenceOutput::Failed) => Vec::new(),
            Some(FenceOutput::Figure(images)) => self.image_blocks(images, true),
            Some(FenceOutput::Table(images)) => self.image_blocks(images, false),
            Some(FenceOutput::Html(html)) => {
                if self.fmt == Format::Html {
                    vec![raw_block(Format::Html, html.as_str())]
                } else {
                    let mut d = Diagnostic::new(
                        codes::E_DSL_RENDER,
                        "HTML output was passed to a Typst job",
                    );
                    if let Some(span) = self.doc.fences.get(number).and_then(|f| f.span.clone()) {
                        d = d.with_span(span);
                    }
                    self.diags.push(d);
                    Vec::new()
                }
            }
        }
    }

    fn plain_code(&self, attr: &Attr, text: &str) -> Block {
        let lang = language(attr);
        match self.fmt {
            Format::Typst => Block::code_block(
                classes(&lang.iter().map(String::as_str).collect::<Vec<_>>()),
                text.into(),
            ),
            Format::Html => raw_block(Format::Html, emit::html::code_block(lang.as_deref(), text)),
        }
    }
}
