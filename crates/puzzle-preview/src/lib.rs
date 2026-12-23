//! `puzzle watch`: rebuild when files change and show the result in a browser.
//!
//! [`serve`] builds one target, serves it on `127.0.0.1`, and builds again
//! when a file the build read (or a workspace file) changes. Open pages reload
//! after every build; a failed build leaves the last good output in place and
//! puts the diagnostics in a banner. `tokio` and `axum` are used here and
//! nowhere else: the runtime lives inside [`serve`].
//!
//! [`review`] is the same loop for `puzzle review`: the page has the source
//! of every block, takes comments, and shows the replies.

mod builder;
mod page;
mod review;
mod run;
mod schedule;
mod server;
mod watch_set;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use puzzle_config::{Env, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_review::Store;

use builder::{PuzzleBuilder, ReviewBuilder};
use run::{Log, Params, run};

pub use review::{Finding, Lint};

/// The server could not start (bind failed, runtime could not be created).
pub const E_PREVIEW_SERVER: &str = "E_PREVIEW_SERVER";
/// The file watcher could not start or lost a path.
pub const E_PREVIEW_WATCH: &str = "E_PREVIEW_WATCH";

/// How long a build that was running at Ctrl-C may take to finish.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// Builds `target` of the workspace at `root` and serves it at
/// `http://127.0.0.1:<port>/` until Ctrl-C, then returns `Ok(())`. A port of 0
/// picks a free one. Progress and diagnostics go to standard error.
///
/// The workspace is read once before anything starts, so a missing or invalid
/// workspace and an unknown target fail here like they do for `build`. Later
/// problems (a broken edit, a broken config file) are shown in the browser and
/// the terminal and the loop goes on.
pub fn serve(root: PathBuf, env: Env, target: String, port: u16) -> Result<(), Diagnostics> {
    let workspace = load(&root, &env, &target)?;
    block_on(Params {
        root,
        env,
        target,
        port,
        any_port: false,
        workspace,
        builder: Arc::new(PuzzleBuilder),
        log: terminal(),
        bound: None,
        settle: run::SETTLE,
        review: None,
    })
}

/// What [`review`] serves and how.
pub struct ReviewOptions {
    pub root: PathBuf,
    pub env: Env,
    pub target: String,
    pub port: u16,
    /// Take a free port when `port` is in use.
    pub any_port: bool,
    /// Called with the URL once the server listens.
    pub opened: Box<dyn FnOnce(&str) + Send>,
    /// Lints the sources after each build. Called on a thread of its own.
    pub lint: Lint,
}

impl std::fmt::Debug for ReviewOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReviewOptions")
            .field("root", &self.root)
            .field("target", &self.target)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// Serves the review of `target` until Ctrl-C, like [`serve`]. A comment file
/// that cannot be read fails here (`E_REVIEW_STORE`); it is never replaced.
pub fn review(options: ReviewOptions) -> Result<(), Diagnostics> {
    let ReviewOptions {
        root,
        env,
        target,
        port,
        any_port,
        opened,
        lint,
    } = options;
    let workspace = load(&root, &env, &target)?;
    let store = Store::new(&workspace.root, &workspace.review.dir, &target);
    // Makes the directory, which has to be there to be watched.
    store.update(|_| ())?;
    let settings = review::Settings {
        store: store.clone(),
        lint,
        token: token()?,
    };
    block_on(Params {
        root,
        env,
        target,
        port,
        any_port,
        workspace,
        builder: Arc::new(ReviewBuilder { store }),
        log: terminal(),
        bound: Some(Box::new(move |address| {
            opened(&format!("http://{address}/"));
        })),
        settle: run::SETTLE,
        review: Some(settings),
    })
}

/// 128 random bits in hexadecimal.
fn token() -> Result<String, Diagnostics> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| {
        Diagnostics::from(Diagnostic::new(
            E_PREVIEW_SERVER,
            format!("cannot make a random token: {e}"),
        ))
    })?;
    Ok(format!("{:032x}", u128::from_ne_bytes(bytes)))
}

/// Reads the workspace, which must have `target`.
fn load(root: &Path, env: &Env, target: &str) -> Result<Workspace, Diagnostics> {
    let workspace = puzzle_config::load(root, env)?;
    if !workspace.targets.iter().any(|t| t.id == target) {
        let known: Vec<&str> = workspace.targets.iter().map(|t| t.id.as_str()).collect();
        return Err(Diagnostic::new(
            codes::E_TARGET_UNKNOWN,
            format!("unknown target `{target}`"),
        )
        .with_hint(format!("enabled targets: {}", known.join(", ")))
        .into());
    }
    Ok(workspace)
}

#[allow(
    clippy::print_stderr,
    reason = "the log of a blocking entry point goes to the terminal"
)]
fn terminal() -> Log {
    Arc::new(|line| eprintln!("{line}"))
}

/// Runs the loop until Ctrl-C.
fn block_on(params: Params) -> Result<(), Diagnostics> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| {
            Diagnostics::from(Diagnostic::new(
                E_PREVIEW_SERVER,
                format!("cannot start the async runtime: {e}"),
            ))
        })?;
    let result = runtime.block_on(run(params, async {
        // Without a handler the default signal action still ends the
        // process, so a failure to install one only means no clean exit.
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    }));
    runtime.shutdown_timeout(SHUTDOWN_GRACE);
    result
}

#[cfg(test)]
mod tests;
