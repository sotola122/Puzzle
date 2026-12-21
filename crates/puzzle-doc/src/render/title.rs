//! Transform 1: the document title.

use weavon_ast::Block;

use super::Ctx;

fn is_h1(b: &Block) -> bool {
    matches!(b, Block::Header(h) if h.0 == 1)
}

/// The index of the title: the first top-level H1.
pub(crate) fn title_index(blocks: &[Block]) -> Option<usize> {
    blocks.iter().position(is_h1)
}

/// The plain text of the first top-level H1, or empty.
pub(crate) fn first_title(blocks: &[Block]) -> String {
    match title_index(blocks).map(|i| &blocks[i]) {
        Some(Block::Header(h)) => Ctx::plain(&h.2),
        _ => String::new(),
    }
}

/// Removes the first top-level H1. False when there is none.
pub(super) fn take_title(blocks: &mut Vec<Block>) -> bool {
    match title_index(blocks) {
        Some(i) => {
            blocks.remove(i);
            true
        }
        None => false,
    }
}
