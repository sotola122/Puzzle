// Ported from sotola122/beautiful-mermaid src/er/types.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

//! Parsed and positioned ER diagrams (`er/types.ts`).

use crate::graph::types::Point;

#[derive(Debug, Clone, PartialEq)]
pub struct ErAttribute {
    pub type_: String,
    pub name: String,
    /// `PK`, `FK`, `UK`.
    pub keys: Vec<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErEntity {
    pub id: String,
    pub label: String,
    pub attributes: Vec<ErAttribute>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    One,
    ZeroOne,
    Many,
    ZeroMany,
}

impl Cardinality {
    pub fn as_str(self) -> &'static str {
        match self {
            Cardinality::One => "one",
            Cardinality::ZeroOne => "zero-one",
            Cardinality::Many => "many",
            Cardinality::ZeroMany => "zero-many",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErRelationship {
    pub entity1: String,
    pub entity2: String,
    pub cardinality1: Cardinality,
    pub cardinality2: Cardinality,
    pub label: String,
    pub identifying: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ErDiagram {
    pub entities: Vec<ErEntity>,
    pub relationships: Vec<ErRelationship>,
}

#[derive(Debug, Clone)]
pub struct PositionedErEntity {
    pub id: String,
    pub label: String,
    pub attributes: Vec<ErAttribute>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub header_height: f64,
    pub row_height: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedErRelationship {
    pub entity1: String,
    pub entity2: String,
    pub cardinality1: Cardinality,
    pub cardinality2: Cardinality,
    pub label: String,
    pub identifying: bool,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Default)]
pub struct PositionedErDiagram {
    pub width: f64,
    pub height: f64,
    pub entities: Vec<PositionedErEntity>,
    pub relationships: Vec<PositionedErRelationship>,
}
