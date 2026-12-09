//! `layout` on small graphs; these need no golden files.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use puzzle_dsl_elk::layout;
use serde_json::json;

fn chain() -> serde_json::Value {
    json!({
        "id": "root",
        "layoutOptions": { "elk.algorithm": "layered", "elk.direction": "RIGHT", "elk.padding": "[top=10,left=10,bottom=10,right=10]" },
        "children": [
            { "id": "a", "width": 40, "height": 20 },
            { "id": "b", "width": 40, "height": 20 }
        ],
        "edges": [{ "id": "e0", "sources": ["a"], "targets": ["b"] }]
    })
}

#[test]
fn lays_out_a_chain_left_to_right() {
    let out = layout(&chain()).expect("layout");
    let x = |i: usize| out["children"][i]["x"].as_f64().unwrap();
    let y = |i: usize| out["children"][i]["y"].as_f64().unwrap();
    assert_eq!((x(0), y(0)), (10.0, 10.0), "the padding is the origin");
    assert_eq!(
        (x(1), y(1)),
        (70.0, 10.0),
        "one node gap between the layers"
    );
    let section = &out["edges"][0]["sections"][0];
    assert_eq!(
        section["startPoint"]["x"].as_f64().unwrap(),
        50.0,
        "the edge leaves a's east side"
    );
    assert!(out["width"].as_f64().unwrap() > 100.0 && out["height"].as_f64().unwrap() > 0.0);
}

#[test]
fn the_input_is_not_modified_and_the_result_is_deterministic() {
    let graph = chain();
    let before = graph.clone();
    let a = layout(&graph).expect("layout");
    let b = layout(&graph).expect("layout");
    assert_eq!(graph, before);
    assert_eq!(a, b);
}

#[test]
fn an_edge_to_an_unknown_node_is_an_error_not_a_panic() {
    let mut graph = chain();
    graph["edges"][0]["targets"] = json!(["missing"]);
    assert!(layout(&graph).is_err());
}

#[test]
fn a_graph_that_is_not_an_object_is_an_error() {
    assert!(layout(&json!([1, 2, 3])).is_err());
}
