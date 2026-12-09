//! Transform 3: alerts (`> [!NOTE]`).

use weavon_ast::{Block, Inline};

use super::{Ctx, classes};
use crate::document::Format;
use crate::emit::{self, raw_block};

const KINDS: [(&str, &str); 5] = [
    ("[!NOTE]", "Note"),
    ("[!TIP]", "Tip"),
    ("[!IMPORTANT]", "Important"),
    ("[!WARNING]", "Warning"),
    ("[!CAUTION]", "Caution"),
];

/// Splits inlines at soft breaks.
fn split_lines(inlines: &[Inline]) -> Vec<Vec<Inline>> {
    let mut lines = vec![Vec::new()];
    for i in inlines {
        if matches!(i, Inline::SoftBreak) {
            lines.push(Vec::new());
        } else if let Some(line) = lines.last_mut() {
            line.push(i.clone());
        }
    }
    lines
}

impl Ctx<'_> {
    /// Turns a block quote that starts with `[!TYPE]` into an alert.
    ///
    /// The rest of the first line is the title. Every line of the body becomes its own
    /// paragraph, as the TypeScript predecessor did.
    pub(super) fn alert(&mut self, quote: &[Block]) -> Option<Block> {
        let Some(Block::Para(first)) = quote.first() else {
            return None;
        };
        let Some(Inline::Str(marker)) = first.first() else {
            return None;
        };
        let (_, label) = KINDS.iter().find(|(m, _)| marker.eq_ignore_ascii_case(m))?;
        let kind = label.to_ascii_lowercase();

        let mut lines = split_lines(&first[1..]).into_iter();
        let title = Self::plain(&lines.next().unwrap_or_default());
        let mut body: Vec<Block> = lines.filter(|l| !l.is_empty()).map(Block::Para).collect();
        for b in &quote[1..] {
            match b {
                Block::Para(inl) => body.extend(
                    split_lines(inl)
                        .into_iter()
                        .filter(|l| !l.is_empty())
                        .map(Block::Para),
                ),
                other => body.push(other.clone()),
            }
        }
        let body = self.blocks(body, false);

        Some(match self.fmt {
            Format::Typst => {
                let inner = self.write_fragment(body);
                raw_block(Format::Typst, emit::typst::alert(&kind, &title, &inner))
            }
            Format::Html => {
                let mut blocks = vec![raw_block(
                    Format::Html,
                    emit::html::alert_title(&kind, label, &title),
                )];
                blocks.extend(body);
                Block::div(
                    classes(&["markdown-alert", &format!("markdown-alert-{kind}")]),
                    blocks,
                )
            }
        })
    }
}
