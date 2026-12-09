//! Transform 1: the document title.

use weavon_ast::Block;

use super::Ctx;

fn is_h1(b: &Block) -> bool {
    matches!(b, Block::Header(h) if h.0 == 1)
}

/// The plain text of the first top-level H1, or empty.
pub(crate) fn first_title(blocks: &[Block]) -> String {
    match blocks.iter().find(|b| is_h1(b)) {
        Some(Block::Header(h)) => Ctx::plain(&h.2),
        _ => String::new(),
    }
}

/// Removes the first top-level H1. False when there is none.
pub(super) fn take_title(blocks: &mut Vec<Block>) -> bool {
    match blocks.iter().position(is_h1) {
        Some(i) => {
            blocks.remove(i);
            true
        }
        None => false,
    }
}
