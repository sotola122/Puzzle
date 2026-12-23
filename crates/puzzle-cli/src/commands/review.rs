//! `puzzle review`: the server for the reviewer, and `list`, `reply` and `wait` for the agent.
//!
//! Only the page resolves a comment: whether an answer is good is the reviewer's decision.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes, slash_path};
use puzzle_preview::{Finding, ReviewOptions};
use puzzle_review::{Anchor, Author, Comment, FORMAT, Position, Store, Turn, now};
use serde_json::{Value, json};

use super::lint::check;
use crate::args::{ReviewArgs, ReviewCommand, ReviewServeArgs};
use crate::ctx::Ctx;
use crate::files::{io_error, pick_target, select_targets, source_files};

/// How often `wait` reads the comments.
const POLL: Duration = Duration::from_millis(500);

pub fn run(ctx: &Ctx, args: ReviewArgs) -> ExitCode {
    let done = match args.command {
        None => serve(ctx, &args.serve),
        Some(ReviewCommand::List(args)) => list(ctx, &args.targets, args.all, args.json),
        Some(ReviewCommand::Reply { id, text }) => reply(ctx, &id, text),
        Some(ReviewCommand::Wait(args)) => wait(
            ctx,
            &args.targets,
            Duration::from_secs(args.timeout),
            args.json,
        ),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(d) => ctx.printer.fail(&d),
    }
}

fn serve(ctx: &Ctx, args: &ReviewServeArgs) -> Result<(), Diagnostics> {
    let workspace = ctx.load()?;
    let target = pick_target(&workspace, args.target.as_deref(), "review")?;
    let opens = !args.no_open && (!cfg!(target_os = "linux") || ctx.environment.display);
    puzzle_preview::review(ReviewOptions {
        root: workspace.root.clone(),
        env: ctx.config_env(),
        target,
        port: args.port.unwrap_or(workspace.preview.port),
        any_port: args.port.is_none(),
        opened: Box::new(move |url| {
            if opens {
                open_browser(url);
            }
        }),
        lint: Arc::new(findings),
    })
}

/// Opens the URL with what the system has for that. The URL is on the
/// terminal too, so a failure is not reported.
fn open_browser(url: &str) {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        // `start` takes the first quoted argument as a window title.
        command.args(["/C", "start", "", url]);
        command
    } else {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut command = Command::new(program);
        command.arg(url);
        command
    };
    let _ = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// What `puzzle lint` finds in the sources of a target. A problem of the run
/// itself, such as a wrong setting, is a finding with its code as the rule.
fn findings(workspace: &Workspace, target: &Target) -> Vec<Finding> {
    if !workspace.lint.enabled {
        return Vec::new();
    }
    let report = source_files(workspace, &workspace.lint.patterns, Some(&[target]))
        .and_then(|files| check(workspace, &[target], &files, false, false));
    let report = match report {
        Ok(report) => report,
        Err(d) => return d.iter().map(|d| problem(workspace, d)).collect(),
    };
    let problems = report.diagnostics.iter().map(|d| problem(workspace, d));
    let messages = report.files.iter().flat_map(|file| {
        let path = relative(workspace, &file.path);
        file.messages.iter().map(move |m| Finding {
            severity: m.severity,
            rule: m.rule.clone(),
            message: m.message.clone(),
            file: path.clone(),
            line: m.line,
            column: m.column,
        })
    });
    problems.chain(messages).collect()
}

fn problem(workspace: &Workspace, d: &Diagnostic) -> Finding {
    let span = d.span.as_ref();
    Finding {
        severity: d.severity,
        rule: d.code.to_owned(),
        message: d.message.clone(),
        file: span.map_or_else(String::new, |s| relative(workspace, &s.file)),
        line: span.map_or(0, |s| s.line),
        column: span.map_or(0, |s| s.column),
    }
}

fn relative(workspace: &Workspace, path: &Path) -> String {
    slash_path(path.strip_prefix(&workspace.root).unwrap_or(path))
}

/// The comments of some targets that `list` or `wait` shows.
#[derive(Debug, Default)]
struct Listing {
    /// Each with the id of its target.
    comments: Vec<(String, Comment)>,
    /// How many drafts the reviewer has not sent.
    drafts: usize,
}

fn read(
    workspace: &Workspace,
    targets: &[&Target],
    wanted: impl Fn(&Comment) -> bool,
) -> Result<Listing, Diagnostics> {
    let mut listing = Listing::default();
    for target in targets {
        let review = Store::new(&workspace.root, &workspace.review.dir, &target.id).read()?;
        for comment in review.comments {
            listing.drafts += usize::from(comment.has_text_draft());
            if wanted(&comment) {
                listing.comments.push((target.id.clone(), comment));
            }
        }
    }
    Ok(listing)
}

fn list(ctx: &Ctx, targets: &[String], all: bool, json: bool) -> Result<(), Diagnostics> {
    let workspace = ctx.load()?;
    let targets = select_targets(&workspace, targets)?;
    let listing = read(&workspace, &targets, |comment| match comment.turn() {
        Turn::Draft => false,
        Turn::Done => all,
        Turn::Agent | Turn::Reviewer => true,
    })?;
    print(&listing, json);
    Ok(())
}

fn wait(ctx: &Ctx, targets: &[String], timeout: Duration, json: bool) -> Result<(), Diagnostics> {
    let workspace = ctx.load()?;
    let targets = select_targets(&workspace, targets)?;
    let started = Instant::now();
    loop {
        let listing = read(&workspace, &targets, |comment| {
            comment.turn() == Turn::Agent
        })?;
        let left = timeout.saturating_sub(started.elapsed());
        if !listing.comments.is_empty() || left.is_zero() {
            print(&listing, json);
            return Ok(());
        }
        std::thread::sleep(POLL.min(left));
    }
}

fn reply(ctx: &Ctx, id: &str, text: String) -> Result<(), Diagnostics> {
    let usage = |message: String| Diagnostics::from(Diagnostic::new(codes::E_USAGE, message));
    let parsed = id
        .split_once('/')
        .and_then(|(target, number)| Some((target, number.parse::<u64>().ok()?)));
    let Some((target, number)) = parsed else {
        return Err(usage(format!(
            "`{id}` is not a comment; it is written <target>/<number>, as `puzzle review list` shows it"
        )));
    };
    let text = if text == "-" {
        let mut read = String::new();
        std::io::stdin()
            .read_to_string(&mut read)
            .map_err(|e| io_error("read", "standard input".as_ref(), &e))?;
        read
    } else {
        text
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(usage("the answer is empty".to_owned()));
    }
    let workspace = ctx.load()?;
    let target = &select_targets(&workspace, &[target.to_owned()])?[0].id;
    Store::new(&workspace.root, &workspace.review.dir, target)
        .update(|review| review.reply(number, text, now()))?
        .map_err(|e| e.diagnostic(target, number))
}

fn print(listing: &Listing, json: bool) {
    if json {
        println!("{:#}", as_json(listing));
    } else {
        print!("{}", as_text(listing));
    }
}

/// White space as single spaces: a quote has the line breaks of the page.
fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Leaves out what only finds the text again.
fn as_json(listing: &Listing) -> Value {
    let comments: Vec<Value> = listing
        .comments
        .iter()
        .map(|(target, comment)| {
            let anchor = comment.anchor.as_ref();
            let messages: Vec<Value> = comment
                .sent()
                .map(|m| json!({"author": m.author, "at": m.at, "body": m.body}))
                .collect();
            json!({
                "id": format!("{target}/{}", comment.id),
                "target": target,
                "turn": comment.turn(),
                "quote": anchor.map(|a| fold(&a.quote)),
                "current": anchor.and_then(|a| a.current.as_deref()).map(fold),
                "heading": anchor.and_then(|a| a.heading.as_deref()),
                "position": anchor.map(|a| a.position),
                "sources": anchor.map_or(&[][..], |a| &a.sources),
                "element": anchor.and_then(|a| a.element.as_ref()),
                "messages": messages,
            })
        })
        .collect();
    json!({"format": FORMAT, "comments": comments, "drafts": listing.drafts})
}

fn as_text(listing: &Listing) -> String {
    let mut out = String::new();
    for (target, comment) in &listing.comments {
        let turn = match comment.turn() {
            Turn::Draft => "draft",
            Turn::Agent => "agent",
            Turn::Reviewer => "reviewer",
            Turn::Done => "done",
        };
        let _ = write!(out, "{target}/{}  [{turn}]", comment.id);
        match &comment.anchor {
            Some(anchor) => write_anchor(&mut out, anchor),
            None => out.push_str("  the whole document\n"),
        }
        for message in comment.sent() {
            let author = match message.author {
                Author::Reviewer => "reviewer",
                Author::Agent => "agent",
            };
            let body = message.body.trim().replace('\n', "\n    ");
            let _ = writeln!(out, "  {author}: {body}");
        }
    }
    let count = |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    let waiting = listing
        .comments
        .iter()
        .filter(|(_, comment)| comment.turn() == Turn::Agent)
        .count();
    let _ = writeln!(
        out,
        "{}, {waiting} for the agent; {} not sent",
        count(listing.comments.len(), "comment"),
        count(listing.drafts, "draft"),
    );
    out
}

fn write_anchor(out: &mut String, anchor: &Anchor) {
    for source in &anchor.sources {
        let _ = write!(out, "  {}:{}", source.file, source.first);
        if source.last != source.first {
            let _ = write!(out, "-{}", source.last);
        }
    }
    if let Some(heading) = &anchor.heading {
        let _ = write!(out, "  {heading}");
    }
    let _ = writeln!(out, "\n  > {}", fold(&anchor.quote));
    match (anchor.position, &anchor.current) {
        (Position::Lost, _) => out.push_str("  position lost\n"),
        (_, Some(current)) if current.trim().is_empty() => out.push_str("  now: (removed)\n"),
        (_, Some(current)) => {
            let _ = writeln!(out, "  now: {}", fold(current));
        }
        (_, None) => {}
    }
    if let Some(element) = &anchor.element {
        let _ = writeln!(out, "  element: {} ({})", element.id, element.source);
    }
}
