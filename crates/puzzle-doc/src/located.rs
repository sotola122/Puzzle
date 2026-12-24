//! Source positions on blocks, for the HTML that is reviewed in the browser.
//!
//! [`locate_blocks`] puts them on the AST that is rendered, from a second AST read with
//! `sourcepos`. [`take`] and [`put`] carry them over the transforms of `render`, which look
//! at the shape of the blocks and must not see the wrappers.

use std::fmt::Write as _;

use weavon_ast::{Attr, Block, CompactString, Inline};

use crate::assemble::LineMap;

/// `<file>:<first line>-<last line>` of a block.
const SRC: &str = "data-src";
/// The id of the design model element a block shows.
const MODEL: &str = "data-model";
/// `<file>:<line>` of that element.
const MODEL_SRC: &str = "data-model-src";
/// Marks a `Div` that only carries attributes: the writers put them on the block inside.
const WRAPPER: &str = "wrapper";

type Attributes = Vec<(CompactString, CompactString)>;

/// The position attributes of one block.
#[derive(Debug, Clone, Default)]
pub(crate) struct Place(Attributes);

impl Place {
    /// The attributes of the assembled lines `first` to `last`; the element is the one of
    /// the first line.
    fn of(map: &LineMap, first: u32, last: u32) -> Option<Self> {
        let mut attributes: Attributes = vec![(SRC.into(), map.source(first, last)?.into())];
        if let Some((id, source)) = map.element(first) {
            attributes.push((MODEL.into(), id.as_str().into()));
            attributes.push((MODEL_SRC.into(), source.as_str().into()));
        }
        Some(Self(attributes))
    }

    fn wrap(self, block: Block) -> Block {
        let mut attributes = self.0;
        attributes.insert(0, (WRAPPER.into(), "1".into()));
        Block::div(Attr::new("", vec![], attributes), vec![block])
    }
}

/// The assembled lines a `data-pos` attribute covers. It is
/// `line:column-line:column`, several ranges separated by `;` and not always in order: the
/// delimiter row of a table comes before its header. A range that ends in column 1 ends
/// with the line before.
fn lines_of(data_pos: &str) -> Option<(u32, u32)> {
    let mut lines: Option<(u32, u32)> = None;
    for range in data_pos.split(';') {
        let (start, end) = range.split_once('-')?;
        let first: u32 = start.split_once(':')?.0.parse().ok()?;
        let (last, column) = end.split_once(':')?;
        let mut last: u32 = last.parse().ok()?;
        if column == "1" && last > first {
            last -= 1;
        }
        lines = Some(lines.map_or((first, last), |(a, b)| (a.min(first), b.max(last))));
    }
    lines
}

fn is_wrapper(attr: &Attr) -> bool {
    attr.get(WRAPPER) == Some("1")
}

/// A block of the `sourcepos` parse without its wrapper, and its lines.
fn unwrap_position(block: Block) -> (Block, Option<(u32, u32)>) {
    let lines = |attr: &Attr| attr.get("data-pos").and_then(lines_of);
    match block {
        Block::Div(mut d) if is_wrapper(&d.0) && d.1.len() == 1 => {
            let found = lines(&d.0);
            (d.1.remove(0), found)
        }
        block => {
            let found = match &block {
                Block::Header(h) => lines(&h.1),
                Block::CodeBlock(c) => lines(&c.0),
                Block::Table(t) => lines(&t.attr),
                Block::Div(d) => lines(&d.0),
                _ => None,
            };
            (block, found)
        }
    }
}

/// Puts the positions of `positioned`, the same document read with `sourcepos`, on `kept`.
///
/// Where the two disagree on the shape, the blocks of that list stay without positions and
/// the container keeps its own. The text of a footnote is inside an inline, and has none.
pub(crate) fn locate_blocks(kept: &mut Vec<Block>, positioned: Vec<Block>, map: &LineMap) {
    if kept.len() != positioned.len() {
        return;
    }
    let blocks = std::mem::take(kept);
    kept.extend(
        blocks
            .into_iter()
            .zip(positioned)
            .map(|(block, positioned)| {
                let (positioned, lines) = unwrap_position(positioned);
                locate(block, positioned, lines, map)
            }),
    );
}

fn locate_items(kept: &mut [Vec<Block>], positioned: Vec<Vec<Block>>, map: &LineMap) {
    if kept.len() == positioned.len() {
        for (item, positioned) in kept.iter_mut().zip(positioned) {
            locate_blocks(item, positioned, map);
        }
    }
}

fn locate(mut block: Block, positioned: Block, lines: Option<(u32, u32)>, map: &LineMap) -> Block {
    if std::mem::discriminant(&block) != std::mem::discriminant(&positioned) {
        return block;
    }
    // A comment is about an item, not about the whole list.
    match (&mut block, positioned) {
        (Block::BulletList(items), Block::BulletList(positioned)) => {
            locate_items(items, positioned, map);
            return block;
        }
        (Block::OrderedList(list), Block::OrderedList(positioned)) => {
            locate_items(&mut list.1, positioned.1, map);
            return block;
        }
        _ => {}
    }
    let Some((first, last)) = lines else {
        return block;
    };
    let Some(place) = Place::of(map, first, last) else {
        return block;
    };
    match &mut block {
        Block::Header(h) => h.1.attributes.extend(place.0),
        Block::CodeBlock(c) => c.0.attributes.extend(place.0),
        Block::Div(d) => d.0.attributes.extend(place.0),
        Block::Table(t) => {
            t.attr.attributes.extend(place.0);
            let rows = t.bodies.iter().map(|body| body.body.len()).sum::<usize>();
            // The header, the delimiter row and one line for each row.
            if rows + 2 == (last - first + 1) as usize {
                let header = t.head.rows.iter_mut().map(|row| (first, row));
                let body = t.bodies.iter_mut().flat_map(|body| &mut body.body);
                for (line, row) in header.chain((first + 2..).zip(body)) {
                    if let Some(place) = Place::of(map, line, line) {
                        row.attr.attributes.extend(place.0);
                    }
                }
            }
        }
        _ => return place.wrap(block),
    }
    block
}

/// Takes the position off a block, with the wrapper that carried it.
pub(crate) fn take(block: Block) -> (Block, Option<Place>) {
    fn pull(attr: &mut Attr) -> Option<Place> {
        let (place, rest): (Attributes, Attributes) = std::mem::take(&mut attr.attributes)
            .into_iter()
            .partition(|(key, _)| [SRC, MODEL, MODEL_SRC].contains(&key.as_str()));
        attr.attributes = rest;
        (!place.is_empty()).then_some(Place(place))
    }
    match block {
        Block::Div(mut d) => {
            let place = pull(&mut d.0);
            if place.is_some() && is_wrapper(&d.0) && d.1.len() == 1 {
                (d.1.remove(0), place)
            } else {
                (Block::Div(d), place)
            }
        }
        Block::CodeBlock(mut c) => {
            let place = pull(&mut c.0);
            (Block::CodeBlock(c), place)
        }
        Block::Header(mut h) => {
            let place = pull(&mut h.1);
            (Block::Header(h), place)
        }
        Block::Table(mut t) => {
            let place = pull(&mut t.attr);
            (Block::Table(t), place)
        }
        block => (block, None),
    }
}

/// Puts a position on a block of the HTML output.
pub(crate) fn put(block: Block, place: &Place) -> Block {
    let attributes = place.0.iter().cloned();
    match block {
        Block::Div(mut d) => {
            d.0.attributes.extend(attributes);
            Block::Div(d)
        }
        Block::Figure(mut f) => {
            f.0.attributes.extend(attributes);
            Block::Figure(f)
        }
        Block::Table(mut t) => {
            t.attr.attributes.extend(attributes);
            Block::Table(t)
        }
        Block::Header(mut h) => {
            h.1.attributes.extend(attributes);
            Block::Header(h)
        }
        // The writer has no element for a `Plain`, so its attributes would be lost.
        Block::Plain(inlines) => Block::Plain(vec![Inline::span(
            Attr::new("", vec![], attributes.collect()),
            inlines,
        )]),
        Block::RawBlock(mut raw) if raw.0.0 == "html" => {
            if let Some(html) = with_attributes(&raw.1, place) {
                raw.1 = html.into();
            }
            Block::RawBlock(raw)
        }
        block => place.clone().wrap(block),
    }
}

/// `html` with the position in its first start tag; `None` when it has none.
fn with_attributes(html: &str, place: &Place) -> Option<String> {
    let name = html
        .match_indices('<')
        .map(|(at, _)| at + 1)
        .find(|&at| html[at..].starts_with(|c: char| c.is_ascii_alphabetic()))?;
    let end = html[name..]
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .map_or(html.len(), |n| name + n);
    let mut out = html[..end].to_string();
    for (key, value) in &place.0 {
        let value = value
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;");
        let _ = write!(out, " {key}=\"{value}\"");
    }
    out.push_str(&html[end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_cover_every_range() {
        assert_eq!(lines_of("5:1-9:1"), Some((5, 8)));
        assert_eq!(lines_of("5:1-5:9"), Some((5, 5)));
        // The delimiter row of a table comes first.
        assert_eq!(lines_of("4:1-4:10;3:1-3:10;5:1-6:10"), Some((3, 6)));
        assert_eq!(lines_of("x"), None);
    }

    #[test]
    fn raw_html_takes_the_position_in_its_first_tag() {
        let place = Place(vec![(SRC.into(), "a\"&b.md:1-2".into())]);
        assert_eq!(
            with_attributes("<!-- c --><table class=\"x\"><tr></tr></table>", &place).as_deref(),
            Some(
                "<!-- c --><table data-src=\"a&quot;&amp;b.md:1-2\" class=\"x\"><tr></tr></table>"
            )
        );
        assert_eq!(with_attributes("text", &place), None);
    }
}
