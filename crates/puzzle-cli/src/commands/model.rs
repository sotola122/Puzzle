//! `puzzle model`: check, export and look up the design model.

use std::fmt::Write as _;
use std::process::ExitCode;

use puzzle_build::model::{Docs, load, load_with};
use puzzle_config::Workspace;
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_model::SchemaKind;
use serde_json::Value;

use crate::args::{ModelArgs, ModelCommand, ModelSchemaArg};
use crate::ctx::Ctx;
use crate::files::write_text;

pub fn run(ctx: &Ctx, args: &ModelArgs) -> ExitCode {
    match &args.command {
        ModelCommand::Schema { kind } => schema(*kind),
        ModelCommand::Check => with_workspace(ctx, check),
        ModelCommand::Export { out } => {
            with_workspace(ctx, |ctx, workspace| export(ctx, workspace, out.as_deref()))
        }
        ModelCommand::Show { id, depth, json } => with_workspace(ctx, |ctx, workspace| {
            show(ctx, workspace, id, *depth, *json)
        }),
        ModelCommand::Ids { suite } => {
            with_workspace(ctx, |ctx, workspace| ids(ctx, workspace, suite.as_deref()))
        }
    }
}

/// Loads the workspace and runs the command on it; a workspace that cannot be loaded fails
/// the command.
fn with_workspace<F>(ctx: &Ctx, command: F) -> ExitCode
where
    F: FnOnce(&Ctx, &Workspace) -> ExitCode,
{
    match ctx.load() {
        Ok(workspace) => command(ctx, &workspace),
        Err(d) => ctx.printer.fail(&d),
    }
}

fn schema(kind: ModelSchemaArg) -> ExitCode {
    let kind = match kind {
        ModelSchemaArg::Model => SchemaKind::Model,
        ModelSchemaArg::Requirements => SchemaKind::Requirements,
        ModelSchemaArg::Test => SchemaKind::Test,
        ModelSchemaArg::Hardware => SchemaKind::Hardware,
        ModelSchemaArg::Software => SchemaKind::Software,
        ModelSchemaArg::Memory => SchemaKind::Memory,
        ModelSchemaArg::Parameters => SchemaKind::Parameters,
        ModelSchemaArg::Events => SchemaKind::Events,
        ModelSchemaArg::Glossary => SchemaKind::Glossary,
        ModelSchemaArg::Hazards => SchemaKind::Hazards,
        ModelSchemaArg::Records => SchemaKind::Records,
        ModelSchemaArg::Frame => SchemaKind::Frame,
        ModelSchemaArg::View => SchemaKind::View,
        ModelSchemaArg::Export => SchemaKind::Export,
    };
    println!("{}", pretty(&puzzle_model::schema(kind)));
    ExitCode::SUCCESS
}

/// Prints every finding, warnings too; the exit code follows the errors.
fn check(ctx: &Ctx, workspace: &Workspace) -> ExitCode {
    match load(workspace) {
        Ok(loaded) => {
            ctx.printer.diagnostics(&loaded.diagnostics);
            ExitCode::SUCCESS
        }
        Err(d) => ctx.printer.fail(&d),
    }
}

fn export(ctx: &Ctx, workspace: &Workspace, out: Option<&std::path::Path>) -> ExitCode {
    let docs = Docs::new(workspace);
    let loaded = match load_with(workspace, &docs) {
        Ok(loaded) => loaded,
        Err(d) => return ctx.printer.fail(&d),
    };
    let value = puzzle_model::export(&loaded.model, &docs, env!("CARGO_PKG_VERSION"));
    let text = format!("{}\n", pretty(&value));
    match out {
        None => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Some(path) => match write_text(&ctx.dir.join(path), &text) {
            Ok(()) => ExitCode::SUCCESS,
            Err(d) => ctx.printer.fail(&Diagnostics::from(d)),
        },
    }
}

fn show(ctx: &Ctx, workspace: &Workspace, id: &str, depth: u32, json: bool) -> ExitCode {
    let loaded = match load(workspace) {
        Ok(loaded) => loaded,
        Err(d) => return ctx.printer.fail(&d),
    };
    let Some(value) = puzzle_model::show(&loaded.model, id, depth) else {
        let d = Diagnostic::new(
            codes::E_MODEL_LINK_UNKNOWN,
            format!("no element has the ID `{id}`"),
        );
        return ctx.printer.fail(&Diagnostics::from(d));
    };
    if json {
        println!("{}", pretty(&value));
    } else {
        print!("{}", show_text(&value));
    }
    ExitCode::SUCCESS
}

fn ids(ctx: &Ctx, workspace: &Workspace, suite: Option<&str>) -> ExitCode {
    match puzzle_model::assign_test_ids(&workspace.root, suite) {
        Ok(report) => {
            for item in &report.assigned {
                ctx.printer.info(format!(
                    "{}:{} {}",
                    ctx.printer.path(&item.file),
                    item.line,
                    item.id
                ));
            }
            ctx.printer.diagnostics(&report.diagnostics);
            if report.diagnostics.has_errors() {
                crate::printer::exit_code(&report.diagnostics)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(d) => ctx.printer.fail(&d),
    }
}

/// JSON with two-space indentation.
#[allow(clippy::expect_used, reason = "invariant: a `Value` is JSON")]
fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value is JSON")
}

fn text_of<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

/// The root element of a `show` result as text: the ID, the kind, the title, where it is
/// written, its attributes as YAML and its links, then the other elements of the result.
fn show_text(shown: &Value) -> String {
    let root = text_of(shown, "root").unwrap_or_default();
    let elements = shown
        .get("elements")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut out = String::new();
    for element in elements.iter().filter(|e| text_of(e, "id") == Some(root)) {
        let _ = writeln!(out, "id: {root}");
        let _ = writeln!(
            out,
            "kind: {}",
            text_of(element, "kind").unwrap_or_default()
        );
        if let Some(title) = text_of(element, "title") {
            let _ = writeln!(out, "title: {title}");
        }
        if let Some(source) = element.get("source") {
            let _ = writeln!(
                out,
                "source: {}:{}",
                text_of(source, "file").unwrap_or_default(),
                source.get("line").and_then(Value::as_u64).unwrap_or(0)
            );
        }
        if let Some(variants) = element.get("variants").and_then(Value::as_array) {
            let names: Vec<&str> = variants.iter().filter_map(Value::as_str).collect();
            let _ = writeln!(out, "variants: {}", names.join(", "));
        }
        for key in ["attrs", "extensions"] {
            if let Some(value) = element.get(key).filter(|v| !is_empty(v)) {
                let _ = writeln!(out, "{key}:");
                out.push_str(&indented(&yaml(value)));
            }
        }
        links(&mut out, element, "links", "to");
        links(&mut out, element, "linked-from", "from");
    }

    let others: Vec<&Value> = elements
        .iter()
        .filter(|e| text_of(e, "id") != Some(root))
        .collect();
    if !others.is_empty() {
        out.push_str("related:\n");
        for element in others {
            let _ = write!(
                out,
                "  {}  {}",
                text_of(element, "id").unwrap_or_default(),
                text_of(element, "kind").unwrap_or_default()
            );
            if let Some(title) = text_of(element, "title") {
                let _ = write!(out, "  {title}");
            }
            out.push('\n');
        }
    }
    out
}

/// A section of `<rel>: <id>` lines, when there are links.
fn links(out: &mut String, element: &Value, key: &str, end: &str) {
    let Some(list) = element
        .get(key)
        .and_then(Value::as_array)
        .filter(|l| !l.is_empty())
    else {
        return;
    };
    let _ = writeln!(out, "{key}:");
    for link in list {
        let _ = writeln!(
            out,
            "  {}: {}",
            text_of(link, "rel").unwrap_or_default(),
            text_of(link, end).unwrap_or_default()
        );
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(map) => map.is_empty(),
        Value::Array(list) => list.is_empty(),
        _ => false,
    }
}

fn yaml(value: &Value) -> String {
    serde_saphyr::to_string(value).unwrap_or_else(|_| format!("{value}\n"))
}

fn indented(text: &str) -> String {
    text.lines().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "  {line}");
        out
    })
}
