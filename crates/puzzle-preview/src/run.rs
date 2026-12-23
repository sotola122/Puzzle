//! The loop: watch, fold, settle, build one at a time, publish.

use std::collections::BTreeMap;
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use notify_debouncer_full::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use puzzle_config::{Env, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use crate::builder::{Builder, Outcome};
use crate::page;
use crate::review::{self, Reviewing};
use crate::schedule::{Request, Scheduler};
use crate::server::{Shared, router};
use crate::watch_set::{WatchSet, classify_batch};
use crate::{E_PREVIEW_SERVER, E_PREVIEW_WATCH};

/// The watcher folds the events of one save into one batch. It hands a batch
/// over once its oldest event is this old, so a long burst arrives as several
/// batches a few milliseconds apart; [`SETTLE`] joins those.
const FOLD: Duration = Duration::from_millis(50);

/// A build starts when no batch has come for this long: a burst of saves is
/// one build.
pub(crate) const SETTLE: Duration = Duration::from_millis(300);

pub(crate) type Log = Arc<dyn Fn(&str) + Send + Sync>;

pub(crate) struct Params {
    pub root: PathBuf,
    pub env: Env,
    pub target: String,
    pub port: u16,
    /// Take a free port when `port` is in use.
    pub any_port: bool,
    /// Already loaded and checked to contain `target`.
    pub workspace: Workspace,
    pub builder: Arc<dyn Builder>,
    pub log: Log,
    /// Receives the address the server listens on, once it does.
    pub bound: Option<Box<dyn FnOnce(SocketAddr) + Send>>,
    /// The quiet time that ends a burst of changes; [`SETTLE`] when serving.
    pub settle: Duration,
    /// Serve the page of `puzzle review` instead of the preview.
    pub review: Option<review::Settings>,
}

/// What a build thread hands back.
struct Finished {
    /// The workspace as it is now; `None` when it could not be loaded, which
    /// makes the next build load it again.
    workspace: Option<Arc<Workspace>>,
    /// What to watch now; `None` when the target is gone from the workspace.
    watch: Option<WatchSet>,
    outcome: Outcome,
    duration: Duration,
}

type Watching = Debouncer<RecommendedWatcher, RecommendedCache>;

#[allow(
    clippy::expect_used,
    reason = "invariant: the caller checked the target"
)]
pub(crate) async fn run(
    params: Params,
    shutdown: impl Future<Output = ()>,
) -> Result<(), Diagnostics> {
    let Params {
        root,
        env,
        target,
        port,
        any_port,
        workspace,
        builder,
        log,
        bound,
        settle,
        review,
    } = params;

    let mut listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await;
    if any_port && matches!(&listener, Err(e) if e.kind() == std::io::ErrorKind::AddrInUse) {
        listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
    }
    let listener =
        listener.map_err(|e| server_error(format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
    let address = listener
        .local_addr()
        .map_err(|e| server_error(format!("cannot read the listening address: {e}")))?;

    let shared = Shared::new(target.clone());
    let review = review.map(|settings| Reviewing::new(settings, shared.clone()));
    let review_file = review.as_ref().map(|r| r.store.path().to_path_buf());
    let server = tokio::spawn({
        let app = match &review {
            Some(review) => review::router(review.clone()),
            None => router(shared.clone()),
        };
        async move { axum::serve(listener, app).await }
    });

    let mut initial_watch = workspace
        .targets
        .iter()
        .find(|t| t.id == target)
        .map(|t| WatchSet::new(&workspace, t))
        .expect("the caller checked the target");
    initial_watch.set_review_file(review_file.clone());
    let watch_set = Arc::new(Mutex::new(initial_watch));

    let (change_tx, mut change_rx) = mpsc::unbounded_channel::<Request>();
    let mut debouncer = new_debouncer(FOLD, None, {
        let watch_set = watch_set.clone();
        let log = log.clone();
        let shared = shared.clone();
        move |result: DebounceEventResult| match result {
            Ok(events) => {
                let set = watch_set.lock().unwrap_or_else(PoisonError::into_inner);
                let paths = events
                    .iter()
                    .filter(|e| !e.kind.is_access())
                    .flat_map(|e| e.paths.iter());
                if paths.clone().any(|path| set.is_review_file(path)) {
                    shared.review_changed();
                }
                if let Some(request) = classify_batch(&set, paths) {
                    let _ = change_tx.send(request);
                }
            }
            Err(errors) => {
                for error in errors {
                    log(&format!("[{E_PREVIEW_WATCH}] {error}"));
                }
            }
        }
    })
    .map_err(|e| {
        Diagnostics::from(Diagnostic::new(
            E_PREVIEW_WATCH,
            format!("cannot start the file watcher: {e}"),
        ))
    })?;
    let mut watched = BTreeMap::new();
    sync_watches(
        &mut debouncer,
        &mut watched,
        lock(&watch_set).directories(),
        &log,
    );

    log(&format!(
        "{} of `{target}` at http://{address}/ (Ctrl-C to stop)",
        if review.is_some() {
            "Review"
        } else {
            "Preview"
        }
    ));
    if let Some(bound) = bound {
        bound(address);
    }

    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Finished>();
    let spawn_build = {
        let root = root.clone();
        let target = target.clone();
        let builder = builder.clone();
        move |request: Request, workspace: Option<Arc<Workspace>>| {
            let (root, env, target, builder, done_tx) = (
                root.clone(),
                env.clone(),
                target.clone(),
                builder.clone(),
                done_tx.clone(),
            );
            tokio::task::spawn_blocking(move || {
                let _ = done_tx.send(build_once(
                    request,
                    workspace,
                    &root,
                    &env,
                    &target,
                    builder.as_ref(),
                ));
            });
        }
    };

    let mut workspace = Some(Arc::new(workspace));
    let mut scheduler = Scheduler::default();
    // The first build is a change like any other.
    if let Some(request) = scheduler.request(Request::default()) {
        spawn_build(request, workspace.clone());
    }

    tokio::pin!(shutdown);
    // The changes of a burst so far, and when the burst counts as over.
    let mut settling: Option<(Request, tokio::time::Instant)> = None;
    loop {
        let deadline = settling.map(|(_, deadline)| deadline);
        tokio::select! {
            () = &mut shutdown => break,
            Some(request) = change_rx.recv() => {
                let merged = settling.map_or(request, |(earlier, _)| earlier.merge(request));
                settling = Some((merged, tokio::time::Instant::now() + settle));
            }
            () = tokio::time::sleep_until(deadline.unwrap_or_else(tokio::time::Instant::now)), if deadline.is_some() => {
                if let Some((request, _)) = settling.take()
                    && let Some(request) = scheduler.request(request)
                {
                    spawn_build(request, workspace.clone());
                }
            }
            Some(finished) = done_rx.recv() => {
                workspace = finished.workspace;
                if let Some(mut next) = finished.watch {
                    next.set_review_file(review_file.clone());
                    if !finished.outcome.ok() {
                        next.keep_inputs_of(&lock(&watch_set));
                    }
                    *lock(&watch_set) = next;
                    sync_watches(&mut debouncer, &mut watched, lock(&watch_set).directories(), &log);
                }
                report(&finished.outcome, finished.duration, &root, &log);
                shared.publish(&finished.outcome, &root);
                if finished.outcome.ok()
                    && let (Some(review), Some(workspace)) = (&review, &workspace)
                {
                    review.clone().lint(workspace.clone(), target.clone());
                }
                if let Some(request) = scheduler.finished() {
                    spawn_build(request, workspace.clone());
                }
            }
        }
    }
    server.abort();
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn server_error(message: String) -> Diagnostics {
    Diagnostic::new(E_PREVIEW_SERVER, message).into()
}

/// One build, on a blocking thread: reload the workspace when asked (or when
/// the last load failed), then build the target.
fn build_once(
    request: Request,
    current: Option<Arc<Workspace>>,
    root: &Path,
    env: &Env,
    target: &str,
    builder: &dyn Builder,
) -> Finished {
    let started = Instant::now();
    let workspace = match current {
        Some(workspace) if !request.reload_config => workspace,
        _ => match puzzle_config::load(root, env) {
            Ok(workspace) => Arc::new(workspace),
            Err(diagnostics) => {
                return Finished {
                    workspace: None,
                    watch: None,
                    outcome: Outcome::failed(diagnostics),
                    duration: started.elapsed(),
                };
            }
        },
    };
    let Some(found) = workspace.targets.iter().find(|t| t.id == target) else {
        let known: Vec<&str> = workspace.targets.iter().map(|t| t.id.as_str()).collect();
        let diagnostic = Diagnostic::new(
            codes::E_TARGET_UNKNOWN,
            format!("target `{target}` is no longer an enabled target"),
        )
        .with_hint(format!("enabled targets: {}", known.join(", ")));
        return Finished {
            workspace: Some(workspace),
            watch: None,
            outcome: Outcome::failed(diagnostic.into()),
            duration: started.elapsed(),
        };
    };
    let outcome = builder.build(&workspace, found);
    let mut watch = WatchSet::new(&workspace, found);
    watch.set_inputs(outcome.inputs.iter().cloned());
    Finished {
        watch: Some(watch),
        workspace: Some(workspace),
        outcome,
        duration: started.elapsed(),
    }
}

fn report(outcome: &Outcome, duration: Duration, base: &Path, log: &Log) {
    for diagnostic in &outcome.diagnostics {
        log(&page::describe(diagnostic, base));
    }
    let millis = duration.as_millis();
    if outcome.ok() {
        log(&format!("Built in {millis} ms"));
    } else {
        log(&format!(
            "Build failed after {millis} ms; still showing the last good output"
        ));
    }
}

/// Makes the registered directories match `wanted`. A directory that cannot be
/// watched (it does not exist yet) is retried at the next build.
fn sync_watches(
    debouncer: &mut Watching,
    registered: &mut BTreeMap<PathBuf, bool>,
    wanted: BTreeMap<PathBuf, bool>,
    log: &Log,
) {
    registered.retain(|path, recursive| {
        let keep = wanted.get(path) == Some(recursive);
        if !keep {
            let _ = debouncer.unwatch(path);
        }
        keep
    });
    for (path, recursive) in wanted {
        if registered.contains_key(&path) || !path.is_dir() {
            continue;
        }
        let mode = if recursive {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        match debouncer.watch(&path, mode) {
            Ok(()) => {
                registered.insert(path, recursive);
            }
            Err(e) => log(&format!(
                "[{E_PREVIEW_WATCH}] cannot watch {}: {e}",
                path.display()
            )),
        }
    }
}
