// Ported from sotola122/beautiful-mermaid src/sequence/types.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

//! Parsed and positioned sequence diagrams (`sequence/types.ts`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorType {
    Participant,
    Actor,
}

impl ActorType {
    pub fn as_str(self) -> &'static str {
        match self {
            ActorType::Participant => "participant",
            ActorType::Actor => "actor",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    pub id: String,
    pub label: String,
    pub kind: ActorType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    Solid,
    Dashed,
}

impl LineStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            LineStyle::Solid => "solid",
            LineStyle::Dashed => "dashed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowHead {
    Filled,
    Open,
}

impl ArrowHead {
    pub fn as_str(self) -> &'static str {
        match self {
            ArrowHead::Filled => "filled",
            ArrowHead::Open => "open",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub from: String,
    pub to: String,
    pub label: String,
    pub line_style: LineStyle,
    pub arrow_head: ArrowHead,
    pub activate: bool,
    pub deactivate: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Divider {
    pub index: usize,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: String,
    pub label: String,
    pub start_index: usize,
    pub end_index: usize,
    pub dividers: Vec<Divider>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotePosition {
    Left,
    Right,
    Over,
}

impl NotePosition {
    pub fn as_str(self) -> &'static str {
        match self {
            NotePosition::Left => "left",
            NotePosition::Right => "right",
            NotePosition::Over => "over",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub actor_ids: Vec<String>,
    pub text: String,
    pub position: NotePosition,
    /// Index of the message the note follows; -1 before the first one.
    pub after_index: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SequenceDiagram {
    pub actors: Vec<Actor>,
    pub messages: Vec<Message>,
    pub blocks: Vec<Block>,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone)]
pub struct PositionedActor {
    pub id: String,
    pub label: String,
    pub kind: ActorType,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct Lifeline {
    pub actor_id: String,
    pub x: f64,
    pub top_y: f64,
    pub bottom_y: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedMessage {
    pub from: String,
    pub to: String,
    pub label: String,
    pub line_style: LineStyle,
    pub arrow_head: ArrowHead,
    pub x1: f64,
    pub x2: f64,
    pub y: f64,
    pub is_self: bool,
}

#[derive(Debug, Clone)]
pub struct Activation {
    pub actor_id: String,
    pub x: f64,
    pub top_y: f64,
    pub bottom_y: f64,
    pub width: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedDivider {
    pub y: f64,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct PositionedBlock {
    pub kind: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub dividers: Vec<PositionedDivider>,
}

#[derive(Debug, Clone)]
pub struct PositionedNote {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub actors: Vec<String>,
    pub position: NotePosition,
}

#[derive(Debug, Clone, Default)]
pub struct PositionedSequence {
    pub width: f64,
    pub height: f64,
    pub actors: Vec<PositionedActor>,
    pub lifelines: Vec<Lifeline>,
    pub messages: Vec<PositionedMessage>,
    pub activations: Vec<Activation>,
    pub blocks: Vec<PositionedBlock>,
    pub notes: Vec<PositionedNote>,
}
