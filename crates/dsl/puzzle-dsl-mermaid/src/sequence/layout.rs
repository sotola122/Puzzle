// Ported from sotola122/beautiful-mermaid src/sequence/layout.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use std::collections::HashMap;

use indexmap::IndexMap;

use super::types::{
    Activation, Lifeline, NotePosition, PositionedActor, PositionedBlock, PositionedDivider,
    PositionedMessage, PositionedNote, PositionedSequence, SequenceDiagram,
};
use crate::text::{
    FONT_SIZE_EDGE_LABEL, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_EDGE_LABEL, FONT_WEIGHT_GROUP_HEADER,
    FONT_WEIGHT_NODE_LABEL, measure_text_width,
};

const PADDING: f64 = 30.0;
const ACTOR_GAP: f64 = 140.0;
const ACTOR_HEIGHT: f64 = 40.0;
const ACTOR_PAD_X: f64 = 16.0;
const HEADER_GAP: f64 = 20.0;
const MESSAGE_ROW_HEIGHT: f64 = 40.0;
const SELF_MESSAGE_HEIGHT: f64 = 30.0;
const ACTIVATION_WIDTH: f64 = 10.0;
const BLOCK_PAD_X: f64 = 10.0;
const BLOCK_PAD_TOP: f64 = 40.0;
const BLOCK_PAD_BOTTOM: f64 = 8.0;
const BLOCK_HEADER_EXTRA: f64 = 28.0;
const DIVIDER_EXTRA: f64 = 24.0;
const NOTE_WIDTH: f64 = 60.0;
const NOTE_PAD_X: f64 = 12.0;
const NOTE_PAD_Y: f64 = 6.0;
const NOTE_GAP: f64 = 10.0;

/// Widest rendered line of a (possibly multi-line) label.
pub(super) fn max_label_line_width(label: &str, font_size: f64, font_weight: f64) -> f64 {
    label
        .split('\n')
        .map(|line| measure_text_width(line, font_size, font_weight))
        .fold(0.0, f64::max)
}

struct Activating {
    start_y: f64,
    depth: usize,
}

/// `layoutSequenceDiagram`.
#[allow(clippy::expect_used, reason = "invariant: non-empty")]
pub fn layout_sequence(diagram: &SequenceDiagram) -> PositionedSequence {
    if diagram.actors.is_empty() {
        return PositionedSequence::default();
    }

    let actor_widths: Vec<f64> = diagram
        .actors
        .iter()
        .map(|a| {
            let text_w = measure_text_width(&a.label, FONT_SIZE_NODE_LABEL, FONT_WEIGHT_NODE_LABEL);
            (text_w + ACTOR_PAD_X * 2.0).max(80.0)
        })
        .collect();

    let mut actor_center_x: Vec<f64> = Vec::new();
    let mut current_x = PADDING + actor_widths[0] / 2.0;
    for i in 0..diagram.actors.len() {
        if i > 0 {
            let min_gap = ACTOR_GAP.max(f64::midpoint(actor_widths[i - 1], actor_widths[i]) + 40.0);
            current_x += min_gap;
        }
        actor_center_x.push(current_x);
    }

    let actor_index: HashMap<&str, usize> = diagram
        .actors
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), i))
        .collect();
    let index_of = |id: &str| actor_index.get(id).copied().unwrap_or(0);

    let actor_y = PADDING;
    let mut actors: Vec<PositionedActor> = diagram
        .actors
        .iter()
        .enumerate()
        .map(|(i, a)| PositionedActor {
            id: a.id.clone(),
            label: a.label.clone(),
            kind: a.kind,
            x: actor_center_x[i],
            y: actor_y,
            width: actor_widths[i],
            height: ACTOR_HEIGHT,
        })
        .collect();

    let mut message_y = actor_y + ACTOR_HEIGHT + HEADER_GAP;
    let mut messages: Vec<PositionedMessage> = Vec::new();

    let mut extra_space_before: HashMap<usize, f64> = HashMap::new();
    for block in &diagram.blocks {
        let prev = extra_space_before
            .get(&block.start_index)
            .copied()
            .unwrap_or(0.0);
        extra_space_before.insert(block.start_index, prev.max(BLOCK_HEADER_EXTRA));
        for div in &block.dividers {
            let prev = extra_space_before.get(&div.index).copied().unwrap_or(0.0);
            extra_space_before.insert(div.index, prev.max(DIVIDER_EXTRA));
        }
    }

    let mut notes_by_after: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, note) in diagram.notes.iter().enumerate() {
        notes_by_after.entry(note.after_index).or_default().push(i);
    }
    let mut positioned_notes: Vec<PositionedNote> = Vec::new();

    let mut activation_stacks: IndexMap<String, Vec<Activating>> = IndexMap::new();
    let mut activations: Vec<Activation> = Vec::new();
    let nesting_offset = 4.0;

    for (msg_idx, msg) in diagram.messages.iter().enumerate() {
        let from_idx = index_of(&msg.from);
        let to_idx = index_of(&msg.to);
        let is_self = msg.from == msg.to;

        let extra = extra_space_before.get(&msg_idx).copied().unwrap_or(0.0);
        if extra > 0.0 {
            message_y += extra;
        }

        let x1 = actor_center_x[from_idx];
        let x2 = actor_center_x[to_idx];
        messages.push(PositionedMessage {
            from: msg.from.clone(),
            to: msg.to.clone(),
            label: msg.label.clone(),
            line_style: msg.line_style,
            arrow_head: msg.arrow_head,
            x1,
            x2,
            y: message_y,
            is_self,
        });

        if msg.activate {
            let stack = activation_stacks.entry(msg.to.clone()).or_default();
            let depth = stack.len();
            stack.push(Activating {
                start_y: message_y,
                depth,
            });
        }

        if msg.deactivate
            && let Some(stack) = activation_stacks.get_mut(&msg.from)
            && let Some(Activating { start_y, depth }) = stack.pop()
        {
            let idx = index_of(&msg.from);
            let x_offset = depth as f64 * nesting_offset;
            activations.push(Activation {
                actor_id: msg.from.clone(),
                x: actor_center_x[idx] - ACTIVATION_WIDTH / 2.0 + x_offset,
                top_y: start_y,
                bottom_y: message_y,
                width: ACTIVATION_WIDTH,
            });
        }

        message_y += if is_self {
            SELF_MESSAGE_HEIGHT + MESSAGE_ROW_HEIGHT
        } else {
            MESSAGE_ROW_HEIGHT
        };

        if let Some(notes_for_msg) = notes_by_after.get(&(msg_idx as i64))
            && !notes_for_msg.is_empty()
        {
            let self_loop_extra = if is_self { SELF_MESSAGE_HEIGHT } else { 0.0 };
            let mut note_y = messages[msg_idx].y + self_loop_extra + 8.0;
            for &ni in notes_for_msg {
                let note = &diagram.notes[ni];
                let note_w = NOTE_WIDTH.max(
                    measure_text_width(&note.text, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL)
                        + NOTE_PAD_X * 2.0,
                );
                let note_h = FONT_SIZE_EDGE_LABEL + NOTE_PAD_Y * 2.0;

                let first_idx = index_of(note.actor_ids.first().map_or("", String::as_str));
                let note_x = match note.position {
                    NotePosition::Left => {
                        actor_center_x[first_idx]
                            - actor_widths[first_idx] / 2.0
                            - note_w
                            - NOTE_GAP
                    }
                    NotePosition::Right => {
                        actor_center_x[first_idx] + actor_widths[first_idx] / 2.0 + NOTE_GAP
                    }
                    NotePosition::Over => {
                        if note.actor_ids.len() > 1 {
                            let last = note.actor_ids.last().map_or("", String::as_str);
                            let last_idx = actor_index.get(last).copied().unwrap_or(first_idx);
                            f64::midpoint(actor_center_x[first_idx], actor_center_x[last_idx])
                                - note_w / 2.0
                        } else {
                            actor_center_x[first_idx] - note_w / 2.0
                        }
                    }
                };

                positioned_notes.push(PositionedNote {
                    text: note.text.clone(),
                    x: note_x,
                    y: note_y,
                    width: note_w,
                    height: note_h,
                    position: note.position,
                    actors: note.actor_ids.clone(),
                });
                note_y += note_h + 4.0;
            }
            message_y = message_y.max(note_y + MESSAGE_ROW_HEIGHT / 2.0);
        }
    }

    for (actor_id, stack) in &activation_stacks {
        for Activating { start_y, depth } in stack {
            let idx = index_of(actor_id);
            let x_offset = *depth as f64 * nesting_offset;
            activations.push(Activation {
                actor_id: actor_id.clone(),
                x: actor_center_x[idx] - ACTIVATION_WIDTH / 2.0 + x_offset,
                top_y: *start_y,
                bottom_y: message_y - MESSAGE_ROW_HEIGHT / 2.0,
                width: ACTIVATION_WIDTH,
            });
        }
    }

    let mut blocks: Vec<PositionedBlock> = diagram
        .blocks
        .iter()
        .map(|block| {
            let start_msg = messages.get(block.start_index);
            let end_msg = messages.get(block.end_index);
            let block_top = start_msg.map_or(message_y, |m| m.y) - BLOCK_PAD_TOP;
            let block_bottom = end_msg.map_or(message_y, |m| m.y) + BLOCK_PAD_BOTTOM + 12.0;

            let mut involved: Vec<usize> = Vec::new();
            for mi in block.start_index..=block.end_index {
                if let Some(m) = diagram.messages.get(mi) {
                    for idx in [index_of(&m.from), index_of(&m.to)] {
                        if !involved.contains(&idx) {
                            involved.push(idx);
                        }
                    }
                }
            }
            if involved.is_empty() {
                involved.extend(0..diagram.actors.len());
            }
            let min_idx = *involved.iter().min().expect("non-empty");
            let max_idx = *involved.iter().max().expect("non-empty");
            let block_left = actor_center_x[min_idx] - actor_widths[min_idx] / 2.0 - BLOCK_PAD_X;
            let block_right = actor_center_x[max_idx] + actor_widths[max_idx] / 2.0 + BLOCK_PAD_X;

            let dividers = block
                .dividers
                .iter()
                .map(|d| {
                    let msg = messages.get(d.index);
                    let msg_y = msg.map_or(message_y, |m| m.y);
                    let mut offset = 28.0;
                    if !d.label.is_empty()
                        && let Some(m) = msg
                        && !m.label.is_empty()
                    {
                        let div_text = format!("[{}]", d.label);
                        let div_w = measure_text_width(
                            &div_text,
                            FONT_SIZE_EDGE_LABEL,
                            FONT_WEIGHT_EDGE_LABEL,
                        );
                        let div_left = block_left + 8.0;
                        let div_right = div_left + div_w;
                        let msg_w = measure_text_width(
                            &m.label,
                            FONT_SIZE_EDGE_LABEL,
                            FONT_WEIGHT_EDGE_LABEL,
                        );
                        let msg_left = if m.is_self {
                            m.x1 + 36.0
                        } else {
                            f64::midpoint(m.x1, m.x2) - msg_w / 2.0
                        };
                        let msg_right = msg_left + msg_w;
                        if div_right > msg_left && div_left < msg_right {
                            offset = 36.0;
                        }
                    }
                    PositionedDivider {
                        y: msg_y - offset,
                        label: d.label.clone(),
                    }
                })
                .collect();

            PositionedBlock {
                kind: block.kind.clone(),
                label: block.label.clone(),
                x: block_left,
                y: block_top,
                width: block_right - block_left,
                height: block_bottom - block_top,
                dividers,
            }
        })
        .collect();

    let mut notes = positioned_notes;

    let diagram_bottom = message_y + PADDING;
    let mut global_min_x = PADDING;
    let mut global_max_x = 0.0f64;
    for a in &actors {
        global_min_x = global_min_x.min(a.x - a.width / 2.0);
        global_max_x = global_max_x.max(a.x + a.width / 2.0);
    }
    for b in &blocks {
        global_min_x = global_min_x.min(b.x);
        global_max_x = global_max_x.max(b.x + b.width);
    }
    for n in &notes {
        global_min_x = global_min_x.min(n.x);
        global_max_x = global_max_x.max(n.x + n.width);
    }
    for m in &messages {
        if m.label.is_empty() {
            continue;
        }
        let label_width =
            max_label_line_width(&m.label, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_EDGE_LABEL);
        if m.is_self {
            let loop_w = 30.0;
            let label_padding = 8.0;
            let label_left = m.x1 + loop_w + label_padding;
            global_max_x = global_max_x.max(label_left + label_width + 8.0);
            continue;
        }
        let mid_x = f64::midpoint(m.x1, m.x2);
        global_min_x = global_min_x.min(mid_x - label_width / 2.0);
        global_max_x = global_max_x.max(mid_x + label_width / 2.0);
    }
    for b in &blocks {
        let tab_full = format!(
            "{}{}",
            b.kind,
            if b.label.is_empty() {
                String::new()
            } else {
                format!(" [{}]", b.label)
            }
        );
        let tab_text = tab_full.split('\n').next().unwrap_or("");
        let tab_width =
            max_label_line_width(tab_text, FONT_SIZE_EDGE_LABEL, FONT_WEIGHT_GROUP_HEADER) + 16.0;
        global_max_x = global_max_x.max(b.x + b.width.max(tab_width));
    }

    let shift_x = if global_min_x < PADDING {
        PADDING - global_min_x
    } else {
        0.0
    };
    if shift_x > 0.0 {
        for a in &mut actors {
            a.x += shift_x;
        }
        for m in &mut messages {
            m.x1 += shift_x;
            m.x2 += shift_x;
        }
        for act in &mut activations {
            act.x += shift_x;
        }
        for b in &mut blocks {
            b.x += shift_x;
        }
        for n in &mut notes {
            n.x += shift_x;
        }
        for x in &mut actor_center_x {
            *x += shift_x;
        }
    }

    let lifelines: Vec<Lifeline> = diagram
        .actors
        .iter()
        .enumerate()
        .map(|(i, a)| Lifeline {
            actor_id: a.id.clone(),
            x: actor_center_x[i],
            top_y: actor_y + ACTOR_HEIGHT,
            bottom_y: diagram_bottom - PADDING,
        })
        .collect();

    let diagram_width = global_max_x + shift_x + PADDING;
    let diagram_height = diagram_bottom;

    PositionedSequence {
        width: diagram_width.max(200.0),
        height: diagram_height.max(100.0),
        actors,
        lifelines,
        messages,
        activations,
        blocks,
        notes,
    }
}
