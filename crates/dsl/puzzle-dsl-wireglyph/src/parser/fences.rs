// Ported from Wireglyph (not publicly available) src/parser/fences.ts (MIT, Copyright (c) sotola122)
//
//! Finding fenced blocks in a Markdown text.
//!
//! Puzzle's Markdown reader hands fences to the renderer already cut out, so
//! these functions are not on the build path. They are the library's own
//! extraction API, ported with it.

use std::sync::LazyLock;

use regex::Regex;

use crate::js;

/// ``^```[ \t]*$`` in line mode (`\n`, `\r\n` and `\r` end a line, as in
/// JavaScript's `m` flag, bar U+2028 and U+2029).
static CLOSING_FENCE: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"(?mR)^```[ \t]*$"));

/// A block as found by [`extract_blocks`]: the text of the opening fence line
/// and everything the public block types derive from it.
pub(crate) struct RawBlock<'a> {
    pub open: &'a str,
    pub line_start: u32,
    pub line_end: u32,
    pub raw_fence: &'a str,
    pub dsl_text: &'a str,
}

/// The opening/closing-fence scan shared by [`extract_named_fence_blocks`] and
/// `extract_packet_blocks`: from each opening fence to the next closing fence;
/// an unclosed fence ends the scan.
pub(crate) fn extract_blocks<'a>(markdown: &'a str, open: &Regex) -> Vec<RawBlock<'a>> {
    let line_of = |end: usize| markdown[..end].matches('\n').count() as u32 + 1;
    let mut blocks = Vec::new();
    let mut search_start = 0;
    while search_start < markdown.len() {
        let Some(open_match) = open.find_at(markdown, search_start) else {
            break;
        };
        let fence_start = open_match.start();
        let after_open = open_match.end();
        let Some(close_match) = CLOSING_FENCE.find_at(markdown, after_open) else {
            break;
        };
        blocks.push(RawBlock {
            open: open_match.as_str(),
            line_start: line_of(fence_start),
            line_end: line_of(close_match.end()),
            raw_fence: js::trim_end(&markdown[fence_start..close_match.start()]),
            dsl_text: js::trim(&markdown[after_open..close_match.start()]),
        });
        search_start = close_match.end();
    }
    blocks
}

/// `FenceBlock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FenceBlock {
    /// The fence name, lower-cased (`registermap`, `memory-map`, ...).
    pub kind: String,
    pub block_index: u32,
    /// 1-based line of the opening fence.
    pub line_start: u32,
    /// 1-based line of the closing fence.
    pub line_end: u32,
    pub raw_fence: String,
    pub dsl_text: String,
}

/// `extractNamedFenceBlocks`: the blocks opened by a fence named in `names`.
pub fn extract_named_fence_blocks(markdown: &str, names: &[&str]) -> Vec<FenceBlock> {
    if names.is_empty() {
        return Vec::new();
    }
    let alternatives: Vec<String> = names.iter().map(|name| regex::escape(name)).collect();
    let open =
        puzzle_dsl_core::static_regex(&format!(r"(?mR)^```(?:{})[ \t]*$", alternatives.join("|")));
    extract_blocks(markdown, &open)
        .into_iter()
        .enumerate()
        .map(|(index, block)| {
            let kind = block
                .open
                .strip_prefix("```")
                .and_then(|rest| rest.split(js::is_space).next())
                .filter(|name| !name.is_empty())
                .unwrap_or(names[0]);
            FenceBlock {
                kind: js::trim(kind).to_lowercase(),
                block_index: index as u32,
                line_start: block.line_start,
                line_end: block.line_end,
                raw_fence: block.raw_fence.to_owned(),
                dsl_text: block.dsl_text.to_owned(),
            }
        })
        .collect()
}

/// `extractWireglyphBlocks`: packet, register map and memory map fences.
pub fn extract_wireglyph_blocks(markdown: &str) -> Vec<FenceBlock> {
    extract_named_fence_blocks(
        markdown,
        &[
            "packet",
            "registermap",
            "register",
            "memorymap",
            "memory-map",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "# Doc\n\n```packet\ntitle: A\n```\n\ntext\n\n```registermap  \nwidth: 8\n```\n\n```packet-table\nx\n```\n\n```memory-map\n[0x0-0xff] ROM\n```\n";

    #[test]
    fn finds_the_named_fences_in_order() {
        let blocks = extract_wireglyph_blocks(DOC);
        let summary: Vec<_> = blocks
            .iter()
            .map(|b| (b.kind.as_str(), b.block_index, b.line_start, b.line_end))
            .collect();
        assert_eq!(
            summary,
            [
                ("packet", 0, 3, 5),
                ("registermap", 1, 9, 11),
                ("memory-map", 2, 17, 19)
            ]
        );
        assert_eq!(blocks[0].dsl_text, "title: A");
        assert_eq!(blocks[0].raw_fence, "```packet\ntitle: A");
        assert_eq!(blocks[1].dsl_text, "width: 8");
    }

    #[test]
    fn an_unclosed_fence_ends_the_scan() {
        let blocks = extract_wireglyph_blocks("```packet\na\n```\n```packet\nb\n");
        assert_eq!(blocks.len(), 1);
    }

    #[test]
    fn crlf_documents_are_scanned_like_javascript() {
        let blocks = extract_wireglyph_blocks("```packet\r\ntitle: A\r\n```\r\n");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].dsl_text, "title: A");
    }
}
