//! The Markdown tree: the node kinds the rules ask about, with byte ranges.

use markdown::mdast::Node as Mdast;
use markdown::{Constructs, ParseOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Paragraph,
    /// textlint's `Str`.
    Text,
    /// textlint's `Code` (inline).
    InlineCode,
    Emphasis,
    Strong,
    Delete,
    Link,
    Image,
    /// HTML, inline or block (textlint's `Html`, comments included).
    Html,
    /// A hard line break.
    Break,
    /// textlint's `Header`.
    Heading,
    BlockQuote,
    List,
    ListItem,
    /// A fenced or indented code block.
    CodeBlock,
    Definition,
    FootnoteDefinition,
    TableCell,
    Other,
}

#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub kind: Kind,
    /// Byte range in the source.
    pub start: usize,
    pub end: usize,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// The `value` textlint nodes carry: the text of `Text`, the code of
    /// `InlineCode`, the alternative text of `Image`, the inside of an HTML
    /// comment.
    pub value: Option<String>,
    /// The target of a `Link` or a `Definition`.
    pub url: Option<String>,
}

pub(crate) struct Doc<'a> {
    pub src: &'a str,
    /// In document order; a parent comes before its children.
    pub nodes: Vec<Node>,
}

impl<'a> Doc<'a> {
    /// Parses the way textlint's Markdown parser does: GFM (tables,
    /// footnotes, strikethrough, task lists, bare-URL links), front matter,
    /// and no lazy continuation lines. A line of a paragraph in a list item
    /// or block quote that lacks the container's prefix ends the container
    /// there, where `CommonMark` would continue the paragraph.
    pub(crate) fn parse(src: &'a str) -> Self {
        // Original offsets of the lines before which a blank line is added.
        let mut breaks: Vec<usize> = Vec::new();
        for _ in 0..4 {
            let text = with_breaks(src, &breaks);
            let mut nodes = parse_nodes(&text);
            let lazy: Vec<usize> = lazy_lines(&text, &nodes)
                .into_iter()
                .map(|p| to_original(p, &breaks))
                .filter(|o| breaks.binary_search(o).is_err())
                .collect();
            if lazy.is_empty() {
                if !breaks.is_empty() {
                    for node in &mut nodes {
                        node.start = to_original(node.start, &breaks);
                        node.end = to_original(node.end, &breaks);
                    }
                }
                return Self { src, nodes };
            }
            breaks.extend(lazy);
            breaks.sort_unstable();
            breaks.dedup();
        }
        // Not reached for sane input: give up on the break-up and take
        // CommonMark's reading.
        Self {
            src,
            nodes: parse_nodes(src),
        }
    }

    pub(crate) fn slice(&self, node: &Node) -> &'a str {
        &self.src[node.start..node.end]
    }

    pub(crate) fn raw(&self, index: usize) -> &'a str {
        self.slice(&self.nodes[index])
    }

    pub(crate) fn has_ancestor(&self, index: usize, kinds: &[Kind]) -> bool {
        let mut parent = self.nodes[index].parent;
        while let Some(p) = parent {
            if kinds.contains(&self.nodes[p].kind) {
                return true;
            }
            parent = self.nodes[p].parent;
        }
        false
    }

    /// `index` and all its descendants, in document order.
    pub(crate) fn descendants(&self, index: usize) -> Vec<usize> {
        let mut out = vec![index];
        let mut i = 0;
        while i < out.len() {
            let current = out[i];
            out.extend(self.nodes[current].children.iter().copied());
            i += 1;
        }
        out.sort_unstable();
        out
    }

    /// textlint-rule-helper's `isPlainStrNode`: a text node directly under a
    /// paragraph and outside block quotes.
    pub(crate) fn is_plain_str(&self, index: usize) -> bool {
        let node = &self.nodes[index];
        node.kind == Kind::Text
            && node
                .parent
                .is_some_and(|p| self.nodes[p].kind == Kind::Paragraph)
            && !self.has_ancestor(index, &[Kind::BlockQuote])
    }
}

fn kind_of(node: &Mdast) -> Kind {
    match node {
        Mdast::Paragraph(_) => Kind::Paragraph,
        Mdast::Text(_) => Kind::Text,
        Mdast::InlineCode(_) => Kind::InlineCode,
        Mdast::Emphasis(_) => Kind::Emphasis,
        Mdast::Strong(_) => Kind::Strong,
        Mdast::Delete(_) => Kind::Delete,
        Mdast::Link(_) => Kind::Link,
        Mdast::Image(_) => Kind::Image,
        Mdast::Html(_) => Kind::Html,
        Mdast::Break(_) => Kind::Break,
        Mdast::Heading(_) => Kind::Heading,
        Mdast::Blockquote(_) => Kind::BlockQuote,
        Mdast::List(_) => Kind::List,
        Mdast::ListItem(_) => Kind::ListItem,
        Mdast::Code(_) => Kind::CodeBlock,
        Mdast::Definition(_) => Kind::Definition,
        Mdast::FootnoteDefinition(_) => Kind::FootnoteDefinition,
        Mdast::TableCell(_) => Kind::TableCell,
        _ => Kind::Other,
    }
}

fn value_of(node: &Mdast) -> Option<String> {
    match node {
        Mdast::Text(t) => Some(t.value.clone()),
        Mdast::InlineCode(c) => Some(c.value.clone()),
        Mdast::Image(i) => Some(i.alt.clone()),
        // The text of a comment, which is all an HTML node can give. The
        // comments that switch rules off are not part of a sentence.
        Mdast::Html(h) if h.value.starts_with("<!--") => {
            let inner = h.value.strip_prefix("<!--").unwrap_or(&h.value);
            (!inner.trim_start().starts_with(crate::suppress::PREFIX))
                .then(|| inner.strip_suffix("-->").unwrap_or(inner).to_string())
        }
        _ => None,
    }
}

fn flatten(node: &Mdast, parent: Option<usize>, src: &str, out: &mut Vec<Node>) {
    let index = out.len();
    let (mut start, mut end) = node
        .position()
        .map_or((0, 0), |p| (p.start.offset, p.end.offset));
    match node {
        // A list item does not end with its line ending in textlint's tree.
        Mdast::ListItem(_) => {
            while end > start && matches!(src.as_bytes()[end - 1], b'\n' | b'\r') {
                end -= 1;
            }
        }
        // markdown-rs starts a text after the backslash of an escape at its
        // start; the other tree starts it at the backslash.
        Mdast::Text(_) if start > 0 && src.as_bytes()[start - 1] == b'\\' => {
            let escaped = src[start..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_punctuation());
            let backslashes = src.as_bytes()[..start]
                .iter()
                .rev()
                .take_while(|&&b| b == b'\\')
                .count();
            if escaped && backslashes % 2 == 1 {
                start -= 1;
            }
        }
        _ => {}
    }
    out.push(Node {
        kind: kind_of(node),
        start,
        end,
        parent,
        children: Vec::new(),
        value: value_of(node),
        url: match node {
            Mdast::Link(l) => Some(l.url.clone()),
            Mdast::Definition(d) => Some(d.url.clone()),
            _ => None,
        },
    });
    if let Some(p) = parent {
        out[p].children.push(index);
    }
    if let Some(children) = node.children() {
        for child in children {
            flatten(child, Some(index), src, out);
        }
    }
}

fn parse_nodes(text: &str) -> Vec<Node> {
    let options = ParseOptions {
        constructs: Constructs {
            frontmatter: true,
            ..Constructs::gfm()
        },
        ..ParseOptions::gfm()
    };
    let mut nodes = Vec::new();
    // Parsing plain Markdown (no MDX) cannot fail.
    if let Ok(root) = markdown::to_mdast(text, &options) {
        flatten(&root, None, text, &mut nodes);
        fix_task_paragraphs(text, &mut nodes);
    }
    nodes
}

/// The paragraph of a task list item (`- [ ] text`): in textlint's tree it
/// starts at the text when text comes first, and at the checkbox when
/// something else (code, a link) does; markdown-rs has it the other way round.
fn fix_task_paragraphs(src: &str, nodes: &mut [Node]) {
    for i in 0..nodes.len() {
        if nodes[i].kind != Kind::Paragraph {
            continue;
        }
        let in_item = nodes[i].parent.is_some_and(|p| {
            nodes[p].kind == Kind::ListItem && nodes[p].children.first() == Some(&i)
        });
        let Some(&first) = nodes[i].children.first() else {
            continue;
        };
        let child_start = nodes[first].start;
        let checkbox = child_start >= 4
            && src.is_char_boundary(child_start - 4)
            && matches!(&src[child_start - 4..child_start], "[ ] " | "[x] " | "[X] ");
        if in_item && checkbox {
            nodes[i].start = if nodes[first].kind == Kind::Text {
                child_start
            } else {
                child_start - 4
            };
        }
    }
}

/// `src` with an empty line inserted before each of the lines starting at the
/// (ascending) original offsets `breaks`.
fn with_breaks(src: &str, breaks: &[usize]) -> String {
    let mut out = String::with_capacity(src.len() + breaks.len());
    let mut last = 0;
    for &b in breaks {
        out.push_str(&src[last..b]);
        out.push('\n');
        last = b;
    }
    out.push_str(&src[last..]);
    out
}

/// The original offset of an offset of the text `with_breaks` made.
fn to_original(offset: usize, breaks: &[usize]) -> usize {
    // The `i`th inserted newline sits at `breaks[i] + i`.
    let inserted_before = breaks
        .iter()
        .enumerate()
        .take_while(|&(i, &b)| b + i < offset)
        .count();
    offset - inserted_before
}

/// The columns of the leading whitespace of `line`; a tab reaches the next
/// multiple of 4.
fn indent_of(line: &str) -> usize {
    let mut col = 0;
    for c in line.chars() {
        match c {
            ' ' => col += 1,
            '\t' => col = (col / 4 + 1) * 4,
            _ => break,
        }
    }
    col
}

/// Offsets of the lines that `CommonMark` takes as lazy continuations of a
/// paragraph in a list item or block quote.
fn lazy_lines(text: &str, nodes: &[Node]) -> Vec<usize> {
    let mut found = Vec::new();
    for node in nodes {
        if node.kind != Kind::Paragraph {
            continue;
        }
        // The nearest container, and whether a block quote is among them.
        let mut parent = node.parent;
        let mut innermost: Option<usize> = None;
        let mut in_quote = false;
        while let Some(p) = parent {
            match nodes[p].kind {
                Kind::ListItem | Kind::BlockQuote => {
                    innermost.get_or_insert(p);
                    in_quote |= nodes[p].kind == Kind::BlockQuote;
                }
                _ => {}
            }
            parent = nodes[p].parent;
        }
        let Some(container) = innermost else { continue };
        // Where the content of the nearest list item starts, in columns.
        let content_column = |item: usize| -> Option<usize> {
            let first = *nodes[item].children.first()?;
            let start = nodes[first].start;
            let line_start = text[..start].rfind('\n').map_or(0, |n| n + 1);
            Some(text[line_start..start].chars().count())
        };
        let raw = &text[node.start..node.end];
        for (offset, _) in raw.match_indices('\n') {
            let line_start = node.start + offset + 1;
            if line_start >= node.end {
                continue;
            }
            let line = &text[line_start..];
            let lazy = if in_quote {
                let t = line.trim_start_matches(' ');
                line.len() - t.len() > 3 || !t.starts_with('>')
            } else {
                match content_column(container) {
                    Some(column) => indent_of(line) < column,
                    None => false,
                }
            };
            if lazy {
                // The rest of the paragraph then belongs to the new paragraph.
                found.push(line_start);
                break;
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(src: &str) -> Vec<String> {
        let doc = Doc::parse(src);
        doc.nodes
            .iter()
            .filter(|n| n.kind == Kind::Paragraph)
            .map(|n| src[n.start..n.end].to_string())
            .collect()
    }

    #[test]
    fn a_lazy_line_ends_the_list_as_in_textlints_parser() {
        assert_eq!(paragraphs("- a\nb\n"), ["a", "b"]);
        assert_eq!(paragraphs("1. a\nb\nc\n"), ["a", "b\nc"]);
        assert_eq!(paragraphs("> a\nb\n"), ["a", "b"]);
        // One space is less than the item's content column.
        let found = paragraphs("- a\n b\n");
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].trim(), "b");
    }

    #[test]
    fn an_indented_continuation_stays_in_the_item() {
        assert_eq!(paragraphs("- a\n  b\n"), ["a\n  b"]);
        assert_eq!(paragraphs("1. a\n   b\n"), ["a\n   b"]);
        assert_eq!(paragraphs("> a\n> b\n"), ["a\n> b"]);
    }

    #[test]
    fn nested_lists_close_one_level_at_a_time() {
        // `c` is indented as the outer item's content: a paragraph of the outer item.
        let doc = Doc::parse("- a\n  - b\n  c\n");
        let c = doc
            .nodes
            .iter()
            .position(|n| n.kind == Kind::Paragraph && doc.slice(n) == "c")
            .expect("c is a paragraph");
        let parent = doc.nodes[c].parent.unwrap();
        assert_eq!(doc.nodes[parent].kind, Kind::ListItem);
        assert_eq!(doc.nodes[parent].start, 0);
    }

    #[test]
    fn offsets_stay_in_the_original_text() {
        let src = "前\n\n- あ\nい\n\n- う\nえ\n";
        let doc = Doc::parse(src);
        let texts: Vec<&str> = doc
            .nodes
            .iter()
            .filter(|n| n.kind == Kind::Text)
            .map(|n| &src[n.start..n.end])
            .collect();
        assert_eq!(texts, ["前", "あ", "い", "う", "え"]);
    }
}
