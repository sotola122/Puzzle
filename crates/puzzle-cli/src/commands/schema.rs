//! `puzzle schema`.

use std::process::ExitCode;

use puzzle_config::SchemaKind;

use crate::args::{SchemaArg, SchemaArgs};

#[allow(clippy::expect_used, reason = "invariant: a schema is JSON")]
pub fn run(args: &SchemaArgs) -> ExitCode {
    let kind = match args.kind {
        SchemaArg::Profile => SchemaKind::Profile,
        SchemaArg::Targets => SchemaKind::Targets,
    };
    let schema = puzzle_config::schema(kind);
    println!(
        "{}",
        serde_json::to_string_pretty(&schema).expect("a schema is JSON")
    );
    ExitCode::SUCCESS
}
