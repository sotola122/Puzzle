//! The Markdown reader: two parses, fence numbering and positions.

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use weavon_ast::walk::walk_blocks_mut;
use weavon_ast::{Attr, Block, Pandoc};
use weavon_core::{Context, FormatSpec, Reader, ReaderOptions, Sources};

use crate::assemble::LineMap;
use crate::document::Fence;

/// `gfm` without alerts, emoji, math and YAML metadata, with `{#id}` attributes.
///
/// Alerts are handled by `render`, front matter by `parse`, and maths is off for
/// this release. That leaves `attributes`, `autolink_bare_uris`, `footnotes`,
/// `gfm_auto_identifiers`, `pipe_tables`, `raw_html`, `strikeout` and `task_lists`.
const READER_SPEC: &str =
    "gfm-alerts-emoji-tex_math_dollars-tex_math_gfm-yaml_metadata_block+attributes";

/// The attribute that carries the fence number to `render`.
pub(crate) const FENCE_ATTR: &str = "puzzle-fence";

fn read_markdown(text: &str, sourcepos: bool) -> Result<Pandoc, Diagnostic> {
    let spec = if sourcepos {
        format!("{READER_SPEC}+sourcepos")
    } else {
        READER_SPEC.to_string()
    };
    let parse_error = |e: weavon_core::Error| {
        Diagnostic::new(codes::E_DOC_PARSE, format!("cannot read the Markdown: {e}"))
    };
    let spec = FormatSpec::parse(&spec);
    let Some(Reader::Text(reader)) = weavon_commonmark::reader(&spec.name) else {
        unreachable!("weavon-commonmark reads gfm");
    };
    let mut options = ReaderOptions::default();
    options.extensions = spec.extensions().map_err(parse_error)?;
    reader
        .read(&Sources::from_text(text), &options, &mut Context::pure())
        .map_err(parse_error)
}

/// The language of a code block.
///
/// With `{...}` attributes weavon puts the attribute classes before the language, so
/// the language is the last class. (A lone `{.class}` is taken for a language.)
pub(crate) fn language(attr: &Attr) -> Option<&str> {
    attr.classes.last().map(weavon_ast::CompactString::as_str)
}

/// Whether a code block is a fence that `Document::fences` lists.
fn is_listed(code: &Block) -> bool {
    matches!(code, Block::CodeBlock(c) if !c.0.has_class("html"))
}

/// `data-pos` is `line:column-line:column`, several ranges separated by `;`.
fn start_of(data_pos: &str) -> Option<(u32, u32)> {
    let first = data_pos.split(';').next()?;
    let start = first.split('-').next()?;
    let (line, column) = start.split_once(':')?;
    Some((line.parse().ok()?, column.parse().ok()?))
}

/// Parses `text` for rendering and lists its fences in document order.
///
/// A first parse with `sourcepos` gives the position of each fence. The second parse,
/// without it, is the AST that is kept; its fences get a number in `FENCE_ATTR`. When the
/// two parses disagree on the number of fences, no fence has a position.
pub(crate) fn read(text: &str, map: &LineMap) -> Result<(Vec<Block>, Vec<Fence>), Diagnostics> {
    let mut with_pos = read_markdown(text, true)?;
    let mut positions: Vec<Option<(u32, u32)>> = Vec::new();
    walk_blocks_mut(&mut with_pos, |b| {
        if is_listed(b) {
            let Block::CodeBlock(c) = b else { return };
            positions.push(c.0.get("data-pos").and_then(start_of));
        }
    });
    drop(with_pos);

    let mut doc = read_markdown(text, false)?;
    let mut fences: Vec<Fence> = Vec::new();
    walk_blocks_mut(&mut doc, |b| {
        if !is_listed(b) {
            return;
        }
        let Block::CodeBlock(c) = b else { return };
        c.0.attributes
            .push((FENCE_ATTR.into(), fences.len().to_string().into()));
        fences.push(Fence {
            info: language(&c.0).unwrap_or_default().to_string(),
            source: c.1.to_string(),
            span: None,
        });
    });

    if positions.len() == fences.len() {
        for (fence, pos) in fences.iter_mut().zip(positions) {
            fence.span = pos.and_then(|(line, column)| -> Option<Span> { map.span(line, column) });
        }
    }
    Ok((doc.blocks, fences))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fences(text: &str) -> Vec<Fence> {
        let map = crate::assemble::Assembled::from_text(text).map;
        read(text, &map).unwrap().1
    }

    #[test]
    fn data_pos_start() {
        assert_eq!(start_of("5:1-9:1"), Some((5, 1)));
        assert_eq!(start_of("12:3-13:1;13:3-14:1"), Some((12, 3)));
        assert_eq!(start_of("x"), None);
    }

    #[test]
    fn fences_in_every_container_have_positions() {
        let md = "# T\n\n```mermaid\nflowchart\n```\n\n> ```packet\n> a\n> ```\n\n- item\n\n  ```bash\n  ls\n  ```\n\n1. one\n\n   ```text\n   x\n   ```\n\n> [!NOTE]\n> t\n>\n> ```apidoc\n> source: a\n> ```\n";
        let f = fences(md);
        let got: Vec<(&str, u32)> = f
            .iter()
            .map(|f| (f.info.as_str(), f.span.as_ref().unwrap().line))
            .collect();
        assert_eq!(
            got,
            [
                ("mermaid", 3),
                ("packet", 7),
                ("bash", 13),
                ("text", 19),
                ("apidoc", 26)
            ]
        );
        assert_eq!(f[0].source, "flowchart");
        assert_eq!(f[1].span.as_ref().unwrap().column, 3);
    }

    #[test]
    fn html_fences_are_not_listed_and_info_is_the_first_class() {
        let f = fences(
            "```html\n<b>x</b>\n```\n\n```c {.numberLines}\nint x;\n```\n\n```\nplain\n```\n",
        );
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].info, "c");
        assert_eq!(f[1].info, "");
        assert_eq!(f[1].source, "plain");
    }

    #[test]
    fn fences_in_tables_footnotes_and_lists_keep_document_order() {
        let md = "a[^1]\n\n[^1]:\n    ```x1\n    n\n    ```\n\n```x2\n```\n";
        let f = fences(md);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].info, "x1");
    }

    #[test]
    fn heading_ids_follow_attributes() {
        let map = crate::assemble::Assembled::from_text("").map;
        let (blocks, _) = read("## 概要 {#overview}\n\n## 用語\n", &map).unwrap();
        let ids: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Header(h) => Some(h.1.id.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["overview", "用語"]);
    }
}
