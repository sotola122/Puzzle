//! Diagnostic codes of beautiful-mermaid, plus the ones Puzzle adds.

/// `packet`, `registermap` and `memorymap` sources belong to Wireglyph.
pub const BM_E_ROUTE_WIREGYPH: &str = "BM_E_ROUTE_WIREGYPH";
/// A layout produced a non-finite number or a root size that is not positive.
pub const BM_E_NONFINITE_GEOMETRY: &str = "BM_E_NONFINITE_GEOMETRY";

// Swimlane diagrams (`src/swimlane/`).
pub const SWL_E_HEADER: &str = "SWL_E_HEADER";
pub const SWL_E_DIRECTION: &str = "SWL_E_DIRECTION";
pub const SWL_E_LANE: &str = "SWL_E_LANE";
pub const SWL_E_NESTED: &str = "SWL_E_NESTED";
pub const SWL_E_END: &str = "SWL_E_END";
pub const SWL_E_STYLE: &str = "SWL_E_STYLE";
pub const SWL_E_SYNTAX: &str = "SWL_E_SYNTAX";
pub const SWL_E_UNSUPPORTED: &str = "SWL_E_UNSUPPORTED";
pub const SWL_E_ROUTING: &str = "SWL_E_ROUTING";
