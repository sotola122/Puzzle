//! `textlint-util-to-string`'s `StringSource`: the plain text of a paragraph
//! or sentence, with a map back to the source.
//!
//! The map is the package's, quirks included: positions of the second and
//! later pieces of a sentence are found by searching the sentence for the
//! piece's text, so a repeated piece maps to its first occurrence. Rules that
//! report such positions only match textlint when the map does the same.

use crate::doc::{Doc, Kind};
use crate::sentence::{SentChild, Sentence};
use crate::text::{byte_at_u16, u16_len};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SType {
    Paragraph,
    Sentence,
    Str,
    WhiteSpace,
    Punctuation,
    Code,
    Link,
    Image,
    Comment,
    /// A node without text of its own whose children give the text.
    Container,
    /// A node that gives no text.
    Silent,
}

/// A node as `StringSource` sees it. Offsets are bytes of the source.
#[derive(Debug, Clone)]
pub(crate) struct SNode {
    pub ty: SType,
    pub start: usize,
    pub end: usize,
    pub value: Option<String>,
    /// The target of a link.
    pub url: Option<String>,
    pub children: Vec<SNode>,
}

pub(crate) enum Replace {
    None,
    /// Replace the value by `mask` repeated for each UTF-16 unit of it.
    Mask(char),
}

fn snode_of(doc: &Doc, index: usize) -> SNode {
    let node = &doc.nodes[index];
    if node.kind == Kind::Html {
        // The package parses HTML: tags give nothing, a comment gives its text.
        return SNode {
            ty: SType::Container,
            start: node.start,
            end: node.end,
            value: None,
            url: None,
            children: node
                .value
                .iter()
                .map(|v| SNode {
                    ty: SType::Comment,
                    start: node.start,
                    end: node.end,
                    value: Some(v.clone()),
                    url: None,
                    children: Vec::new(),
                })
                .collect(),
        };
    }
    let ty = match node.kind {
        Kind::Text => SType::Str,
        Kind::InlineCode => SType::Code,
        Kind::Link => SType::Link,
        Kind::Image => SType::Image,
        Kind::Break => SType::Silent,
        Kind::Emphasis | Kind::Strong | Kind::Delete => SType::Container,
        _ => SType::Container,
    };
    SNode {
        ty,
        start: node.start,
        end: node.end,
        value: node.value.clone(),
        url: node.url.clone(),
        children: node.children.iter().map(|&c| snode_of(doc, c)).collect(),
    }
}

/// The paragraph as a node whose children are the document's inline nodes.
pub(crate) fn paragraph_node(doc: &Doc, paragraph: usize) -> SNode {
    let node = &doc.nodes[paragraph];
    SNode {
        ty: SType::Paragraph,
        start: node.start,
        end: node.end,
        value: None,
        url: None,
        children: node.children.iter().map(|&c| snode_of(doc, c)).collect(),
    }
}

/// A sentence as a node: the pieces `sentence-splitter` made, and the
/// document's nodes it passed through.
pub(crate) fn sentence_node(doc: &Doc, sentence: &Sentence) -> SNode {
    let piece = |ty, start: usize, end: usize| SNode {
        ty,
        start,
        end,
        value: Some(doc.src[start..end].to_string()),
        url: None,
        children: Vec::new(),
    };
    SNode {
        ty: SType::Sentence,
        start: sentence.start,
        end: sentence.end,
        value: None,
        url: None,
        children: sentence
            .children
            .iter()
            .map(|c| match *c {
                SentChild::Str { start, end } => piece(SType::Str, start, end),
                SentChild::WhiteSpace { start, end } => piece(SType::WhiteSpace, start, end),
                SentChild::Punctuation { start, end } => piece(SType::Punctuation, start, end),
                SentChild::Node(n) => snode_of(doc, n),
            })
            .collect(),
    }
}

struct TokenMap {
    original: (usize, usize),
    intermediate: (usize, usize),
    generated: (usize, usize),
}

pub(crate) struct StringSource {
    text: String,
    text_units: usize,
    maps: Vec<TokenMap>,
    root_start: usize,
}

struct Ir {
    original: (usize, usize),
    intermediate: (usize, usize),
    value: String,
}

impl StringSource {
    pub(crate) fn new(src: &str, root: &SNode, replacer: &dyn Fn(&SNode) -> Replace) -> Self {
        let mut source = Self {
            text: String::new(),
            text_units: 0,
            maps: Vec::new(),
            root_start: root.start,
        };
        source.stringify(src, root, root, None, replacer);
        source
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    fn rel(&self, src: &str, node: &SNode) -> (usize, usize) {
        let before = |b: usize| u16_len(&src[self.root_start.min(b)..b]);
        // A node can start before the root only in odd trees; treat it as 0.
        (before(node.start), before(node.end))
    }

    fn value_of(
        &self,
        src: &str,
        root: &SNode,
        node: &SNode,
        parent: Option<&SNode>,
        replacer: &dyn Fn(&SNode) -> Replace,
    ) -> Option<Ir> {
        let _ = root;
        let mut value = node.value.clone();
        match replacer(node) {
            Replace::None => {}
            Replace::Mask(mask) => {
                let units = value.as_deref().map_or(0, u16_len);
                value = Some(std::iter::repeat_n(mask, units).collect());
            }
        }
        let value = value.filter(|v| !v.is_empty())?;
        let parent = parent?;
        if parent.ty == SType::Paragraph && node.ty == SType::Str {
            let range = self.rel(src, node);
            return Some(Ir {
                original: range,
                intermediate: range,
                value,
            });
        }
        let container = if parent.ty == SType::Paragraph {
            node
        } else {
            parent
        };
        let raw = &src[container.start..container.end];
        // `raw.indexOf(value, 1)`: avoid matching `!` with `![`.
        let from = byte_at_u16(raw, 1);
        let padding_left = raw[from..]
            .find(&value)
            .map_or(0, |b| u16_len(&raw[..from + b]));
        let raw_units = u16_len(raw);
        let value_units = u16_len(&value);
        let padding_right = raw_units as isize - (padding_left + value_units) as isize;
        let original = self.rel(src, container);
        Some(Ir {
            original,
            intermediate: (
                original.0 + padding_left,
                (original.1 as isize - padding_right).max(0) as usize,
            ),
            value,
        })
    }

    fn stringify(
        &mut self,
        src: &str,
        root: &SNode,
        node: &SNode,
        parent: Option<&SNode>,
        replacer: &dyn Fn(&SNode) -> Replace,
    ) -> Option<Ir> {
        if node.ty == SType::Silent {
            return None;
        }
        if let Some(ir) = self.value_of(src, root, node, parent, replacer) {
            return Some(ir);
        }
        for child in &node.children {
            if let Some(ir) = self.stringify(src, root, child, Some(node), replacer) {
                self.add_token_map(&ir);
            }
        }
        None
    }

    fn add_token_map(&mut self, ir: &Ir) {
        let text_length = ir.intermediate.1.saturating_sub(ir.intermediate.0);
        let start = if self.maps.is_empty() {
            0
        } else {
            self.text_units
        };
        self.text_units += u16_len(&ir.value);
        self.text.push_str(&ir.value);
        self.maps.push(TokenMap {
            original: ir.original,
            intermediate: ir.intermediate,
            generated: (start, start + text_length),
        });
    }

    /// `originalIndexFromIndex`: the offset, in UTF-16 units from the start of
    /// the root node, of the source character that the generated text has at
    /// `generated_index` (in UTF-16 units).
    pub(crate) fn original_index_from_index(
        &self,
        generated_index: usize,
        is_end: bool,
    ) -> Option<usize> {
        let mut first = None;
        let mut last = None;
        for (i, map) in self.maps.iter().enumerate() {
            let hit = match self.maps.get(i + 1) {
                Some(next) => {
                    map.generated.0 <= generated_index && generated_index <= next.generated.0
                }
                None => map.generated.0 <= generated_index && generated_index <= map.generated.1,
            };
            if hit {
                first.get_or_insert(i);
                last = Some(i);
            }
        }
        let hit = &self.maps[if is_end { first? } else { last? }];
        let outer = generated_index as isize - hit.generated.0 as isize;
        let inner = hit.intermediate.0 as isize - hit.original.0 as isize;
        let index = outer + inner + hit.original.0 as isize;
        usize::try_from(index).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Doc;
    use crate::sentence::{DEFAULT_SEPARATORS, split};

    fn paragraph(doc: &Doc) -> usize {
        doc.nodes
            .iter()
            .position(|n| n.kind == Kind::Paragraph)
            .unwrap()
    }

    #[test]
    fn code_is_masked_and_links_give_their_text() {
        let src = "見て`a,b`と[リンク](http://x)です。";
        let doc = Doc::parse(src);
        let p = paragraph(&doc);
        let sentences = split(&doc, p, &DEFAULT_SEPARATORS);
        let node = sentence_node(&doc, &sentences[0]);
        let source = StringSource::new(src, &node, &|n| {
            if n.ty == SType::Code {
                Replace::Mask('_')
            } else {
                Replace::None
            }
        });
        assert_eq!(source.as_str(), "見て___とリンクです。");
    }

    #[test]
    fn a_str_of_a_paragraph_maps_by_its_own_range() {
        let src = "前\n\nあい`x`うえ";
        let doc = Doc::parse(src);
        let p = doc
            .nodes
            .iter()
            .rposition(|n| n.kind == Kind::Paragraph)
            .unwrap();
        let node = paragraph_node(&doc, p);
        let source = StringSource::new(src, &node, &|_| Replace::None);
        assert_eq!(source.as_str(), "あいxうえ");
        // `う` is generated index 3 and sits at offset 5 of the paragraph.
        assert_eq!(source.original_index_from_index(3, false), Some(5));
    }
}
