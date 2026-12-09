//! Block structure of a Markdown text, read with markdown-rs.

use markdown::mdast::{Heading, List, Node, Paragraph};
use markdown::{ParseOptions, to_mdast};

pub(crate) struct Scan<'a> {
    pub text: &'a str,
    pub root: Node,
    line_starts: Vec<usize>,
}

impl<'a> Scan<'a> {
    /// `None` when the text cannot be read as Markdown.
    pub fn new(text: &'a str) -> Option<Self> {
        let mut options = ParseOptions::gfm();
        options.constructs.frontmatter = true;
        let root = to_mdast(text, &options).ok()?;
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Some(Self {
            text,
            root,
            line_starts,
        })
    }

    /// Byte offset where the 1-based `line` starts.
    pub fn line_start(&self, line: usize) -> usize {
        self.line_starts[line - 1]
    }

    /// The 1-based `line` without its line break.
    pub fn line_range(&self, line: usize) -> (usize, usize) {
        let start = self.line_start(line);
        let end = self
            .line_starts
            .get(line)
            .map_or(self.text.len(), |next| next - 1);
        (start, end)
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Every list in the document, in document order.
    pub fn lists(&self) -> Vec<&List> {
        let mut found = Vec::new();
        let mut stack = vec![&self.root];
        while let Some(node) = stack.pop() {
            if let Node::List(list) = node {
                found.push(list);
            }
            if let Some(children) = node.children() {
                stack.extend(children.iter().rev());
            }
        }
        found
    }

    /// The direct children of the document.
    pub fn blocks(&self) -> &[Node] {
        self.root.children().map_or(&[], Vec::as_slice)
    }
}

/// A block-level node of the document root.
pub(crate) enum Block<'a> {
    Heading(&'a Heading),
    Paragraph(&'a Paragraph),
}

impl Scan<'_> {
    /// Root-level headings and paragraphs in document order.
    pub fn root_blocks(&self) -> Vec<Block<'_>> {
        self.blocks()
            .iter()
            .filter_map(|node| match node {
                Node::Heading(h) => Some(Block::Heading(h)),
                Node::Paragraph(p) => Some(Block::Paragraph(p)),
                _ => None,
            })
            .collect()
    }
}
