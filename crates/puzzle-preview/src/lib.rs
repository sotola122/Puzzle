//! `puzzle watch`: rebuild when files change and show the result in a browser.
//!
//! [`serve`] builds one target, serves it on `127.0.0.1`, and builds again
//! when a file the build read (or a workspace file) changes. Open pages reload
//! after every build; a failed build leaves the last good output in place and
//! puts the diagnostics in a banner. `tokio` and `axum` are used here and
//! nowhere else: the runtime lives inside [`serve`].

mod builder;
mod page;
mod run;
mod schedule;
mod server;
mod watch_set;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use puzzle_config::Env;
use puzzle_diag::{Diagnostic, Diagnostics, codes};

use builder::PuzzleBuilder;
use run::{Log, Params, run};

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
#[allow(
    clippy::print_stderr,
    reason = "serve is the blocking entry point of `puzzle watch`; its log goes to the terminal"
)]
pub fn serve(root: PathBuf, env: Env, target: String, port: u16) -> Result<(), Diagnostics> {
    let workspace = puzzle_config::load(&root, &env)?;
    if !workspace.targets.iter().any(|t| t.id == target) {
        let known: Vec<&str> = workspace.targets.iter().map(|t| t.id.as_str()).collect();
        return Err(Diagnostic::new(
            codes::E_TARGET_UNKNOWN,
            format!("unknown target `{target}`"),
        )
        .with_hint(format!("enabled targets: {}", known.join(", ")))
        .into());
    }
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
    let log: Log = Arc::new(|line| eprintln!("{line}"));
    let result = runtime.block_on(run(
        Params {
            root,
            env,
            target,
            port,
            workspace,
            builder: Arc::new(PuzzleBuilder),
            log,
            bound: None,
            settle: run::SETTLE,
        },
        async {
            // Without a handler the default signal action still ends the
            // process, so a failure to install one only means no clean exit.
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
        },
    ));
    runtime.shutdown_timeout(SHUTDOWN_GRACE);
    result
}

#[cfg(test)]
mod tests;
