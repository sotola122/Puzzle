//! The Markdown reader: two parses, fence numbering and positions.

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use weavon_ast::walk::{query_inlines, walk_blocks_mut};
use weavon_ast::{Attr, Block, Inline, Pandoc};
use weavon_core::shared::stringify;
use weavon_core::{Context, FormatSpec, Reader, ReaderOptions, Sources};

use crate::assemble::LineMap;
use crate::document::{Fence, visit_numbered};
use crate::located;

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

/// Where a heading is and what it says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HeadingSite {
    /// The heading line in the original file.
    pub(crate) span: Option<Span>,
    /// The text of the heading as written: inline Markdown, without the `#` marks (or
    /// the setext underline), the closing `#`s and a trailing `{#id}` attribute block.
    pub(crate) source: Option<String>,
}

/// The heading ID a link points at, and where the link starts.
pub(crate) type HeadingLink = (String, Option<Span>);

/// What [`read`] takes from a text.
pub(crate) struct Read {
    /// The AST. Its fences carry their number in [`FENCE_ATTR`].
    pub(crate) blocks: Vec<Block>,
    pub(crate) fences: Vec<Fence>,
    /// One entry for each heading `visit_numbered` finds.
    pub(crate) heading_sites: Vec<HeadingSite>,
    /// The `#id` links in document order.
    pub(crate) links: Vec<HeadingLink>,
}

/// The heading text as written, from the line and column where the heading starts in
/// `lines` (the lines of the parsed text). `None` when the lines do not look like a heading.
fn heading_source(lines: &[&str], line: u32, column: u32) -> Option<String> {
    let first = *lines.get(line.checked_sub(1)? as usize)?;
    let from = first
        .get(column.saturating_sub(1) as usize..)
        .unwrap_or(first)
        .trim_start_matches(|c: char| c == '>' || c.is_whitespace());
    let content = if from.starts_with('#') {
        atx_content(from)
    } else {
        // Setext: the content lines run up to the underline.
        let mut parts = vec![from.trim()];
        let mut found = false;
        for raw in &lines[line as usize..] {
            let t = raw
                .trim_start_matches(|c: char| c == '>' || c.is_whitespace())
                .trim_end();
            if t.is_empty() {
                break;
            }
            if t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-') {
                found = true;
                break;
            }
            parts.push(t);
        }
        if !found || parts[0].is_empty() {
            return None;
        }
        parts.join(" ")
    };
    Some(strip_attributes(&content).trim().to_string())
}

/// The text of an ATX heading line without the opening and the closing `#`s.
fn atx_content(line: &str) -> String {
    let s = line.trim_start_matches('#').trim();
    let body = s.trim_end_matches('#');
    if body.len() < s.len() && (body.is_empty() || body.ends_with(char::is_whitespace)) {
        body.trim_end().to_string()
    } else {
        s.to_string()
    }
}

/// Removes a trailing `{#id .class key=value}` block.
fn strip_attributes(s: &str) -> &str {
    let Some(t) = s.strip_suffix('}') else {
        return s;
    };
    let Some(open) = t.rfind('{') else {
        return s;
    };
    let (before, inner) = (&t[..open], &t[open + 1..]);
    let attributes = inner.starts_with(['#', '.']) || inner.contains('=');
    if attributes && (before.is_empty() || before.ends_with(char::is_whitespace)) {
        before.trim_end()
    } else {
        s
    }
}

/// Parses `text` for rendering and lists its fences in document order.
///
/// A first parse with `sourcepos` gives the position of each fence and each heading. The
/// second parse, without it, is the AST that is kept; its fences get a number in
/// `FENCE_ATTR`. When the two parses disagree on the number of fences, no fence has a
/// position. A heading the source-position parse cannot be matched with gets a default
/// site. A heading whose text cannot be cut out of the lines has no `source`.
///
/// With `located`, the blocks of the AST carry their position (see [`crate::located`]).
pub(crate) fn read(text: &str, map: &LineMap, located: bool) -> Result<Read, Diagnostics> {
    let mut with_pos = read_markdown(text, true)?;
    let mut positions: Vec<Option<(u32, u32)>> = Vec::new();
    let mut heading_entries: Vec<(Option<(u32, u32)>, String)> = Vec::new();
    walk_blocks_mut(&mut with_pos, |b| {
        if !is_listed(b) {
            return;
        }
        let Block::CodeBlock(c) = b else { return };
        positions.push(c.0.get("data-pos").and_then(start_of));
    });
    visit_numbered(&with_pos.blocks, &mut |b| {
        if let Block::Header(h) = b {
            heading_entries.push((
                h.1.get("data-pos").and_then(start_of),
                stringify(&h.2).to_string(),
            ));
        }
    });
    let mut links: Vec<HeadingLink> = Vec::new();
    query_inlines(&with_pos.blocks, |i| {
        if let Inline::Link(link) = i
            && let Some(id) = link.2.url.strip_prefix('#')
        {
            let span = link
                .0
                .get("data-pos")
                .and_then(start_of)
                .and_then(|(line, column)| map.span(line, column));
            links.push((id.to_string(), span));
        }
    });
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
    let mut headings: Vec<String> = Vec::new();
    visit_numbered(&doc.blocks, &mut |b| {
        if let Block::Header(h) = b {
            headings.push(stringify(&h.2).to_string());
        }
    });
    let lines: Vec<&str> = text.split('\n').collect();
    let heading_sites = align_heading_sites(&heading_entries, &headings, &lines, map);
    if located {
        located::locate_blocks(&mut doc.blocks, with_pos.blocks, map);
    }
    Ok(Read {
        blocks: doc.blocks,
        fences,
        heading_sites,
        links,
    })
}

/// Aligns the heading sites of the source-position parse with the headings of the kept
/// AST by heading text in source order. Only a heading without a counterpart gets a
/// default site.
fn align_heading_sites(
    entries: &[(Option<(u32, u32)>, String)],
    headings: &[String],
    lines: &[&str],
    map: &LineMap,
) -> Vec<HeadingSite> {
    let mut sites = Vec::with_capacity(headings.len());
    let mut next = 0;
    for text in headings {
        let matched = entries
            .iter()
            .enumerate()
            .skip(next)
            .find(|(_, (_, entry_text))| entry_text == text)
            .map(|(i, (pos, _))| (i, *pos));
        match matched {
            Some((i, pos)) => {
                next = i + 1;
                sites.push(match pos {
                    Some((line, column)) => HeadingSite {
                        span: map.span(line, column),
                        source: heading_source(lines, line, column),
                    },
                    None => HeadingSite::default(),
                });
            }
            None => sites.push(HeadingSite::default()),
        }
    }
    sites
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fences(text: &str) -> Vec<Fence> {
        let map = crate::assemble::Assembled::from_text(text).map;
        read(text, &map, false).unwrap().fences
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
        let blocks = read("## 概要 {#overview}\n\n## 用語\n", &map, false)
            .unwrap()
            .blocks;
        let ids: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Header(h) => Some(h.1.id.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["overview", "用語"]);
    }

    #[test]
    fn heading_sites_align_by_position_when_parses_disagree() {
        let text = "## A\n\n## C\n";
        let map = crate::assemble::Assembled::from_text(text).map;
        let lines: Vec<&str> = text.split('\n').collect();
        let entries = vec![
            (Some((1, 1)), "A".to_string()),
            (Some((3, 1)), "C".to_string()),
        ];
        let headings = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let sites = align_heading_sites(&entries, &headings, &lines, &map);
        assert_eq!(sites.len(), 3);
        let a = sites[0].span.as_ref().unwrap();
        assert_eq!(a.line, 1);
        assert_eq!(sites[0].source.as_deref(), Some("A"));
        assert!(sites[1].span.is_none());
        assert!(sites[1].source.is_none());
        let c = sites[2].span.as_ref().unwrap();
        assert_eq!(c.line, 3);
        assert_eq!(sites[2].source.as_deref(), Some("C"));

        // An extra heading in the source-position parse is skipped, not shifted.
        let entries = vec![
            (Some((1, 1)), "A".to_string()),
            (Some((2, 1)), "Extra".to_string()),
            (Some((3, 1)), "C".to_string()),
        ];
        let headings = vec!["A".to_string(), "C".to_string()];
        let sites = align_heading_sites(&entries, &headings, &lines, &map);
        assert_eq!(sites.len(), 2);
        assert_eq!(sites[1].span.as_ref().unwrap().line, 3);
        assert_eq!(sites[1].source.as_deref(), Some("C"));
    }
}
