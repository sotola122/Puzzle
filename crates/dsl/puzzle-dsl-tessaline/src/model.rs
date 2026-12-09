// Ported from sotola122/Tessaline src/model-normalized.ts (MIT, Copyright sotola122)
//
//! The normalised form of a spec: what the HTML and SVG renderers draw.
//! It serialises to the JSON of the golden `normalized.json` files (camelCase
//! keys, `undefined` properties omitted).

use indexmap::IndexMap;
use serde::Serialize;

use crate::value::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedSpec {
    /// The spec's `info` mapping as written (it may carry extra keys).
    pub info: Value,
    pub operations: Vec<NormalizedOperation>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedOperation {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub interface_type: String,
    pub transport: String,
    pub pattern: String,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<NormalizedAddress>,
    pub meta_rows: Vec<KeyValueRow>,
    pub binding_rows: Vec<KeyValueRow>,
    pub delivery_rows: Vec<KeyValueRow>,
    pub retry_rows: Vec<KeyValueRow>,
    pub generic_tables: Vec<NormalizedGenericTable>,
    pub parameter_tables: Vec<NormalizedFieldTable>,
    pub message_tables: Vec<NormalizedFieldTable>,
    pub response_rows: Vec<NormalizedResponseRow>,
    pub error_rows: Vec<NormalizedErrorRow>,
    pub examples: Vec<NormalizedExample>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedAddress {
    pub kind: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeyValueRow {
    pub key: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedGenericTable {
    /// Selector of the table (`gatt-service`, ...). Not part of the golden JSON.
    #[serde(skip)]
    pub id: String,
    pub title: String,
    pub columns: Vec<NormalizedGenericColumn>,
    pub rows: Vec<IndexMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedGenericColumn {
    pub key: &'static str,
    pub label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedFieldTable {
    /// Selector of the table (`parameters.path`, `request`, ...). Not part of
    /// the golden JSON.
    #[serde(skip)]
    pub id: String,
    pub title: String,
    pub rows: Vec<NormalizedFieldRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedFieldRow {
    pub path: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<bool>,
    pub depth: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedResponseRow {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedErrorRow {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// As written in the spec; only `true` and `false` mean something.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retryable: Option<Value>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NormalizedExample {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub value: String,
}

/// The `include` filter of a render request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Include {
    pub transport: Option<String>,
    pub interface_type: Option<String>,
    pub pattern: Option<String>,
    pub tags: Option<Vec<String>>,
}
