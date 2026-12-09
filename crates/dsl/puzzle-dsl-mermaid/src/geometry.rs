// Ported from sotola122/beautiful-mermaid src/geometry-guard.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! `assertFiniteGeometry`: a layout with a non-finite number, or a root `width` or `height`
//! that is not positive, is an error.

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{diagnostic, js_number};

use crate::codes;

/// Collects the numbers of a layout in the order the original walks them.
#[derive(Debug)]
pub struct Guard {
    kind: &'static str,
    problems: Vec<(String, String)>,
}

impl Guard {
    pub fn new(kind: &'static str) -> Guard {
        Guard {
            kind,
            problems: Vec::new(),
        }
    }

    /// Visits one number at `path` (e.g. `flowchart.nodes[0].x`, relative to the kind).
    pub fn num(&mut self, path: &str, value: f64) {
        if self.problems.len() >= 8 {
            return;
        }
        let full = format!("{}.{path}", self.kind);
        if !value.is_finite() {
            let text = if value.is_nan() {
                "NaN"
            } else if value > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            };
            self.problems
                .push((full.clone(), format!("{full} = {text}")));
            return;
        }
        let is_root_dimension = !path.contains('.') && !path.contains('[');
        if (path == "width" || path == "height") && value <= 0.0 && is_root_dimension {
            self.problems.push((
                full.clone(),
                format!("{full} = {} (must be > 0)", js_number(value)),
            ));
        }
    }

    /// `Ok` when every number was fine; otherwise one diagnostic per problem.
    pub fn finish(self) -> Result<(), Diagnostics> {
        if self.problems.is_empty() {
            return Ok(());
        }
        Err(self
            .problems
            .into_iter()
            .map(|(_, message)| diagnostic(codes::BM_E_NONFINITE_GEOMETRY, message))
            .collect())
    }
}
