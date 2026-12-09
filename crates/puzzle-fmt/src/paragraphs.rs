//! Paragraph number removal.

use crate::edit::{Edit, apply};
use crate::number::prefix_len;
use crate::scan::{Block, Scan};

/// Removes the leading number (`1.2.3 `) of body paragraphs that follow the
/// first H2-H6 heading.
pub(crate) fn remove(text: &str) -> String {
    let Some(scan) = Scan::new(text) else {
        return text.to_owned();
    };
    let mut edits = Vec::new();
    let mut under_heading = false;
    for block in scan.root_blocks() {
        match block {
            Block::Heading(heading) => {
                under_heading |= (2..=6).contains(&heading.depth);
            }
            Block::Paragraph(paragraph) if under_heading => {
                let Some(pos) = &paragraph.position else {
                    continue;
                };
                let start = pos.start.offset;
                let rest = &text[start..];
                let Some(len) = prefix_len(rest, 2) else {
                    continue;
                };
                if matches!(rest.as_bytes().get(len), None | Some(b'\n' | b'\r')) {
                    continue;
                }
                edits.push(Edit::replace(start, start + len, ""));
            }
            Block::Paragraph(_) => {}
        }
    }
    apply(text, edits)
}
