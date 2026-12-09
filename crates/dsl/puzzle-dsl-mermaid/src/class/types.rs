// Ported from sotola122/beautiful-mermaid src/class/types.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

//! Parsed and positioned class diagrams (`class/types.ts`).

use crate::graph::types::Point;

#[derive(Debug, Clone, PartialEq)]
pub struct ClassMember {
    /// `+`, `-`, `#`, `~` or empty.
    pub visibility: String,
    pub name: String,
    pub type_: Option<String>,
    pub is_static: bool,
    pub is_abstract: bool,
    pub is_method: bool,
    pub params: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassNode {
    pub id: String,
    pub label: String,
    pub annotation: Option<String>,
    pub attributes: Vec<ClassMember>,
    pub methods: Vec<ClassMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationshipType {
    Inheritance,
    Composition,
    Aggregation,
    Association,
    Dependency,
    Realization,
}

impl RelationshipType {
    pub fn as_str(self) -> &'static str {
        match self {
            RelationshipType::Inheritance => "inheritance",
            RelationshipType::Composition => "composition",
            RelationshipType::Aggregation => "aggregation",
            RelationshipType::Association => "association",
            RelationshipType::Dependency => "dependency",
            RelationshipType::Realization => "realization",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerAt {
    From,
    To,
}

impl MarkerAt {
    pub fn as_str(self) -> &'static str {
        match self {
            MarkerAt::From => "from",
            MarkerAt::To => "to",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassRelationship {
    pub from: String,
    pub to: String,
    pub type_: RelationshipType,
    pub marker_at: MarkerAt,
    pub label: Option<String>,
    pub from_cardinality: Option<String>,
    pub to_cardinality: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassDiagram {
    pub classes: Vec<ClassNode>,
    pub relationships: Vec<ClassRelationship>,
}

#[derive(Debug, Clone)]
pub struct PositionedClassNode {
    pub id: String,
    pub label: String,
    pub annotation: Option<String>,
    pub attributes: Vec<ClassMember>,
    pub methods: Vec<ClassMember>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub header_height: f64,
    pub attr_height: f64,
    pub method_height: f64,
}

#[derive(Debug, Clone)]
pub struct PositionedClassRelationship {
    pub from: String,
    pub to: String,
    pub type_: RelationshipType,
    pub marker_at: MarkerAt,
    pub label: Option<String>,
    pub from_cardinality: Option<String>,
    pub to_cardinality: Option<String>,
    pub points: Vec<Point>,
    pub label_position: Option<Point>,
}

#[derive(Debug, Clone, Default)]
pub struct PositionedClassDiagram {
    pub width: f64,
    pub height: f64,
    pub classes: Vec<PositionedClassNode>,
    pub relationships: Vec<PositionedClassRelationship>,
}
