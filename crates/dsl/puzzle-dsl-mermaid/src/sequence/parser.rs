// Ported from sotola122/beautiful-mermaid src/sequence/parser.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use super::types::{
    Actor, ActorType, ArrowHead, Block, Divider, LineStyle, Message, Note, NotePosition,
    SequenceDiagram,
};
use crate::text::normalize_br_tags;

struct OpenBlock {
    kind: String,
    label: String,
    start_index: usize,
    dividers: Vec<Divider>,
}

/// `parseSequenceDiagram`: `lines` are the trimmed, non-comment lines; the first is the header.
#[allow(clippy::expect_used, reason = "invariant: open block")]
pub fn parse_sequence(lines: &[String]) -> SequenceDiagram {
    let mut diagram = SequenceDiagram::default();
    let mut stack: Vec<OpenBlock> = Vec::new();

    for line in lines.iter().skip(1) {
        if let Some(c) = re!(r"^(participant|actor)\s+(\S+?)(?:\s+as\s+(.+))?$").captures(line) {
            let kind = if &c[1] == "actor" {
                ActorType::Actor
            } else {
                ActorType::Participant
            };
            let id = c[2].to_owned();
            let raw = c.get(3).map_or(id.as_str(), |m| m.as_str().trim());
            let label = normalize_br_tags(raw);
            if !diagram.actors.iter().any(|a| a.id == id) {
                diagram.actors.push(Actor { id, label, kind });
            }
            continue;
        }

        if let Some(c) =
            re!(r"(?i)^Note\s+(left of|right of|over)\s+([^:]+):\s*(.+)$").captures(line)
        {
            let pos = c[1].to_lowercase();
            let actors_str = c[2].trim().to_owned();
            let text = normalize_br_tags(c[3].trim());
            let ids: Vec<String> = actors_str.split(',').map(|s| s.trim().to_owned()).collect();
            for id in &ids {
                ensure_actor(&mut diagram, id);
            }
            let position = match pos.as_str() {
                "left of" => NotePosition::Left,
                "right of" => NotePosition::Right,
                _ => NotePosition::Over,
            };
            diagram.notes.push(Note {
                actor_ids: ids,
                text,
                position,
                after_index: diagram.messages.len() as i64 - 1,
            });
            continue;
        }

        if let Some(c) = re!(r"^(loop|alt|opt|par|critical|break|rect)\s*(.*)$").captures(line) {
            stack.push(OpenBlock {
                kind: c[1].to_owned(),
                label: normalize_br_tags(c[2].trim()),
                start_index: diagram.messages.len(),
                dividers: Vec::new(),
            });
            continue;
        }

        if !stack.is_empty()
            && let Some(c) = re!(r"^(else|and)\s*(.*)$").captures(line)
        {
            let label = normalize_br_tags(c[2].trim());
            let index = diagram.messages.len();
            stack
                .last_mut()
                .expect("open block")
                .dividers
                .push(Divider { index, label });
            continue;
        }

        if line == "end"
            && let Some(done) = stack.pop()
        {
            diagram.blocks.push(Block {
                kind: done.kind,
                label: done.label,
                start_index: done.start_index,
                end_index: diagram
                    .messages
                    .len()
                    .saturating_sub(1)
                    .max(done.start_index),
                dividers: done.dividers,
            });
            continue;
        }

        let message = re!(r"^(\S+?)\s*(--?>?>|--?[)x]|--?>>|--?>)\s*([+-]?)(\S+?)\s*:\s*(.+)$")
            .captures(line)
            .or_else(|| {
                re!(r"^(\S+?)\s*(->>|-->>|-\)|--\)|-x|--x|->|-->)\s*([+-]?)(\S+?)\s*:\s*(.+)$")
                    .captures(line)
            });
        if let Some(c) = message {
            let from = c[1].to_owned();
            let arrow = c[2].to_owned();
            let mark = c[3].to_owned();
            let to = c[4].to_owned();
            let label = normalize_br_tags(c[5].trim());
            ensure_actor(&mut diagram, &from);
            ensure_actor(&mut diagram, &to);
            diagram.messages.push(Message {
                from,
                to,
                label,
                line_style: if arrow.starts_with("--") {
                    LineStyle::Dashed
                } else {
                    LineStyle::Solid
                },
                arrow_head: if arrow.contains(">>") || arrow.contains('x') {
                    ArrowHead::Filled
                } else {
                    ArrowHead::Open
                },
                activate: mark == "+",
                deactivate: mark == "-",
            });
        }
    }
    diagram
}

fn ensure_actor(diagram: &mut SequenceDiagram, id: &str) {
    if !diagram.actors.iter().any(|a| a.id == id) {
        diagram.actors.push(Actor {
            id: id.to_owned(),
            label: id.to_owned(),
            kind: ActorType::Participant,
        });
    }
}
