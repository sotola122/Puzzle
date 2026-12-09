//! Isolation layer for `elk-layout`; the EPL-2.0 boundary.
//!
//! `elk-layout` is a Rust port of the Eclipse Layout Kernel (EPL-2.0 OR
//! GPL-3.0-or-later; Puzzle uses it under EPL-2.0, see `NOTICE`). This crate is
//! the only place that names it. It takes the JSON graph that `elkjs` takes
//! and returns the JSON graph `elkjs` returns, so the Mermaid port needs no
//! knowledge of the engine behind it.
//!
//! Puzzle's own code here is Apache-2.0. Patches to `elk-layout`, if
//! ever needed, go into `vendor/` of this crate and keep the EPL-2.0 licence.

use serde_json::Value;

/// Lays out an ELK JSON graph (`elk.algorithm`, `layoutOptions`, `children`,
/// `edges`, ...) and returns the laid-out graph: the input with `x`, `y`,
/// `width`, `height` on nodes and labels, `sections` on edges and the size of
/// the root.
///
/// # Errors
///
/// Returns the engine's message when the graph is invalid or the layout fails.
/// A panic inside the engine is converted to an error too.
pub fn layout(graph: &Value) -> Result<Value, String> {
    // The engine reports misuse through `Err`; a panic would be a bug in it.
    // Contain it so that one broken diagram cannot take the build down.
    let input = graph.clone();
    match std::panic::catch_unwind(|| elk_layout::layout_value(input, "{}")) {
        Ok(result) => result,
        Err(payload) => Err(panic_message(&payload)),
    }
}

fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    let text = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_string());
    format!("ELK layout panicked: {text}")
}
