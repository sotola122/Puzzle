//! The whole loop with a fake builder: real files, real watcher, real socket.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use puzzle_config::{Env, Target, Workspace};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_review::Store;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::oneshot;

use crate::builder::{Builder, Outcome};
use crate::run::{Log, Params, SETTLE, run};
use crate::serve;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Writes a small workspace and returns its root.
fn workspace(dir: &Path) {
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "build-targets.toml",
        "[[targets]]\nid = \"docs\"\nroot = \"docs\"\n",
    );
    write("config/build-profile.toml", "version = \"2\"\n");
    write("docs/src/index.md", "# Doc\n");
}

#[derive(Default)]
struct Fake {
    builds: AtomicUsize,
    fail: AtomicBool,
    /// `[preview] port` as each build saw it: shows which config it read.
    ports: Mutex<Vec<u16>>,
    /// The text of the entry file as each build found it.
    seen: Mutex<Vec<String>>,
    html: PathBuf,
}

impl Builder for Arc<Fake> {
    fn build(&self, workspace: &Workspace, target: &Target) -> Outcome {
        self.builds.fetch_add(1, Ordering::SeqCst);
        self.ports.lock().unwrap().push(workspace.preview.port);
        let entry = std::fs::read_to_string(&target.entry).unwrap_or_default();
        self.seen.lock().unwrap().push(entry);
        if self.fail.load(Ordering::SeqCst) {
            return Outcome::failed(Diagnostic::new(codes::E_PDF_COMPILE, "<broken>").into());
        }
        std::fs::write(&self.html, "<html><body>built</body></html>").unwrap();
        Outcome {
            html: Some(self.html.clone()),
            inputs: vec![target.entry.clone()],
            ..Outcome::default()
        }
    }
}

struct Running {
    dir: TempDir,
    fake: Arc<Fake>,
    settle: Duration,
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<Result<(), Diagnostics>>,
}

async fn start(port: u16) -> Result<Running, Diagnostics> {
    start_settling(port, SETTLE).await
}

async fn start_settling(port: u16, settle: Duration) -> Result<Running, Diagnostics> {
    start_with(port, settle, false, |_| None).await
}

async fn start_with(
    port: u16,
    settle: Duration,
    any_port: bool,
    review: impl FnOnce(&Path) -> Option<crate::review::Settings>,
) -> Result<Running, Diagnostics> {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path());
    let fake = Arc::new(Fake {
        html: dir.path().join("out.html"),
        ..Fake::default()
    });
    let env = Env::default();
    let loaded = puzzle_config::load(dir.path(), &env).unwrap();
    let (bound_tx, bound_rx) = oneshot::channel();
    let (stop, stop_rx) = oneshot::channel::<()>();
    let log: Log = Arc::new(|_| {});
    let task = tokio::spawn(run(
        Params {
            root: dir.path().to_path_buf(),
            env,
            target: "docs".into(),
            port,
            any_port,
            workspace: loaded,
            builder: Arc::new(fake.clone()),
            log,
            bound: Some(Box::new(move |address| {
                let _ = bound_tx.send(address);
            })),
            settle,
            review: review(dir.path()),
        },
        async {
            let _ = stop_rx.await;
        },
    ));
    match tokio::time::timeout(TIMEOUT, bound_rx).await {
        Ok(Ok(address)) => Ok(Running {
            dir,
            fake,
            settle,
            address,
            stop,
            task,
        }),
        _ => Err(task
            .await
            .unwrap()
            .expect_err("did not bind, yet did not fail")),
    }
}

impl Running {
    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    /// Opens `/events`; the reader is positioned after the response headers.
    async fn events(&self) -> BufReader<TcpStream> {
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream
            .write_all(b"GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut reader = BufReader::new(stream);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            if line == "\r\n" {
                return reader;
            }
        }
    }

    /// Waits until no build follows, and opens `/events` with the generation of the last one.
    /// The watcher can report the files `start_with` wrote late, as a change of its own.
    async fn quiet(&self) -> (BufReader<TcpStream>, u64) {
        until_generation(&mut self.events().await, 1).await;
        let mut builds = 0;
        while builds != self.fake.builds.load(Ordering::SeqCst) {
            builds = self.fake.builds.load(Ordering::SeqCst);
            tokio::time::sleep(self.settle + Duration::from_millis(500)).await;
        }
        let mut events = self.events().await;
        let (name, generation) = next_event(&mut events).await;
        assert_eq!(name, "hello");
        (events, generation.parse().unwrap())
    }

    async fn get(&self, path: &str) -> String {
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }

    async fn stop(self) {
        let _ = self.stop.send(());
        tokio::time::timeout(TIMEOUT, self.task)
            .await
            .expect("did not stop")
            .unwrap()
            .unwrap();
    }
}

/// The next server-sent event as `(name, data)`. Chunked framing lines and
/// keep-alive comments are skipped.
async fn next_event(reader: &mut BufReader<TcpStream>) -> (String, String) {
    let read = async {
        let (mut name, mut data) = (None, None);
        loop {
            let mut line = String::new();
            assert_ne!(
                reader.read_line(&mut line).await.unwrap(),
                0,
                "stream ended"
            );
            let line = line.trim_end();
            if let Some(n) = line.strip_prefix("event: ") {
                name = Some(n.to_string());
            } else if let Some(d) = line.strip_prefix("data: ") {
                data = Some(d.to_string());
            } else if line.is_empty()
                && let (Some(n), Some(d)) = (name.take(), data.take())
            {
                return (n, d);
            }
        }
    };
    tokio::time::timeout(TIMEOUT, read).await.expect("no event")
}

/// Reads events until the page would be showing build `generation` or later.
/// Returns the event that got there.
async fn until_generation(reader: &mut BufReader<TcpStream>, generation: u64) -> (String, String) {
    loop {
        let (name, data) = next_event(reader).await;
        let reached = match name.as_str() {
            "hello" | "reload" => data.parse::<u64>().unwrap() >= generation,
            "failed" => true,
            _ => false,
        };
        if reached {
            return (name, data);
        }
    }
}

async fn until(condition: impl Fn() -> bool) {
    tokio::time::timeout(TIMEOUT, async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("condition not reached");
}

#[tokio::test(flavor = "multi_thread")]
async fn listens_on_the_loopback_interface_only() {
    let running = start(0).await.unwrap();
    assert_eq!(running.address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_ne!(running.address.port(), 0);
    running.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_port_is_an_error_not_a_panic() {
    let taken = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let error = start(port).await.err().expect("should not bind");
    assert_eq!(error.iter().next().unwrap().code, crate::E_PREVIEW_SERVER);
}

#[tokio::test(flavor = "multi_thread")]
async fn builds_at_start_and_again_after_a_source_change() {
    let running = start(0).await.unwrap();
    let mut events = running.events().await;
    until_generation(&mut events, 1).await;
    assert!(running.get("/").await.contains("built"));

    std::fs::write(running.path("docs/src/index.md"), "# Doc\n\nmore\n").unwrap();
    let (name, data) = until_generation(&mut events, 2).await;
    assert_eq!((name.as_str(), data.as_str()), ("reload", "2"));
    assert!(running.fake.builds.load(Ordering::SeqCst) >= 2);
    running.stop().await;
}

/// A burst of saves is one build. The watcher may hand a long burst over as
/// several batches; the quiet time that ends a burst is made much longer than
/// the whole burst here, so the result does not depend on how the watcher of
/// the OS cuts its batches.
#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_edits_is_one_build() {
    const SETTLE_FOR_TEST: Duration = Duration::from_millis(1500);
    let running = start_settling(0, SETTLE_FOR_TEST).await.unwrap();
    let (mut events, built) = running.quiet().await;
    let builds = running.fake.builds.load(Ordering::SeqCst);
    for n in 0..10 {
        std::fs::write(running.path("docs/src/index.md"), format!("# Doc\n\n{n}\n")).unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    until_generation(&mut events, built + 1).await;
    // Nothing else is queued: no other build follows.
    tokio::time::sleep(SETTLE_FOR_TEST + Duration::from_millis(500)).await;
    assert_eq!(running.fake.builds.load(Ordering::SeqCst), builds + 1);
    let seen = running.fake.seen.lock().unwrap().clone();
    assert_eq!(seen.last().map(String::as_str), Some("# Doc\n\n9\n"));
    running.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_config_change_reloads_the_workspace_before_building() {
    let running = start(0).await.unwrap();
    let mut events = running.events().await;
    until_generation(&mut events, 1).await;

    std::fs::write(
        running.path("config/build-profile.toml"),
        "version = \"2\"\n[preview]\nport = 4321\n",
    )
    .unwrap();
    until(|| running.fake.ports.lock().unwrap().last() == Some(&4321)).await;
    running.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_build_shows_a_banner_over_the_last_good_page_and_recovers() {
    let running = start(0).await.unwrap();
    let (mut events, built) = running.quiet().await;

    running.fake.fail.store(true, Ordering::SeqCst);
    std::fs::write(running.path("docs/src/index.md"), "# Doc\n\nbroken\n").unwrap();
    let (name, data) = until_generation(&mut events, built + 1).await;
    assert_eq!(name, "failed");
    assert!(data.contains("&lt;broken&gt;"), "{data}");
    let page = running.get("/").await;
    assert!(page.contains("built"));
    assert!(page.contains("&lt;broken&gt;"));

    let (mut events, built) = running.quiet().await;
    running.fake.fail.store(false, Ordering::SeqCst);
    std::fs::write(running.path("docs/src/index.md"), "# Doc\n\nfixed\n").unwrap();
    let (name, _) = until_generation(&mut events, built + 1).await;
    assert_eq!(name, "reload");
    assert!(!running.get("/").await.contains("&lt;broken&gt;"));
    running.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_config_file_is_reported_and_loaded_again_once_fixed() {
    let running = start(0).await.unwrap();
    let (mut events, built) = running.quiet().await;

    std::fs::write(running.path("config/build-profile.toml"), "version = [\n").unwrap();
    let (name, data) = until_generation(&mut events, built + 1).await;
    assert_eq!(name, "failed");
    assert!(data.contains("E_CONFIG_PARSE"), "{data}");

    // A plain source change must not reuse the workspace that failed to load.
    std::fs::write(
        running.path("config/build-profile.toml"),
        "version = \"2\"\n[preview]\nport = 5555\n",
    )
    .unwrap();
    until(|| running.fake.ports.lock().unwrap().last() == Some(&5555)).await;
    running.stop().await;
}

#[test]
fn serve_refuses_a_missing_workspace_and_an_unknown_target() {
    let dir = tempfile::tempdir().unwrap();
    let error = serve(dir.path().to_path_buf(), Env::default(), "docs".into(), 0).unwrap_err();
    assert_eq!(
        error.iter().next().unwrap().code,
        codes::E_WORKSPACE_NOT_FOUND
    );

    workspace(dir.path());
    let error = serve(dir.path().to_path_buf(), Env::default(), "nope".into(), 0).unwrap_err();
    let first = error.iter().next().unwrap();
    assert_eq!(first.code, codes::E_TARGET_UNKNOWN);
    assert!(first.hint.as_deref().unwrap().contains("docs"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_review_takes_a_free_port_when_the_usual_one_is_busy() {
    let taken = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let running = start_with(port, SETTLE, true, |_| None).await.unwrap();
    assert_ne!(running.address.port(), port);
    running.stop().await;
}

/// The reply of an agent comes from another process, through the comment file.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_of_the_comments_reaches_the_page_without_a_build() {
    let running = start_with(0, SETTLE, false, |root| {
        let store = Store::new(root, &root.join("reviews"), "docs");
        store.update(|_| ()).unwrap();
        Some(crate::review::Settings {
            store,
            lint: Arc::new(|_, target| {
                vec![crate::Finding {
                    severity: puzzle_diag::Severity::Warning,
                    rule: "forbid".into(),
                    message: format!("in {}", target.id),
                    file: "docs/src/index.md".into(),
                    line: 1,
                    column: 1,
                }]
            }),
            token: "t".into(),
        })
    })
    .await
    .unwrap();
    let mut events = running.events().await;
    until_generation(&mut events, 1).await;
    // The findings of the first build may be there before the page listens.
    loop {
        let state = running.get("/review").await;
        if state.contains("in docs") {
            assert!(state.contains(r#""severity":"warning""#), "{state}");
            break;
        }
        assert_eq!(next_event(&mut events).await.0, "review");
    }

    let (mut events, _) = running.quiet().await;
    let builds = running.fake.builds.load(Ordering::SeqCst);
    let root = running.path("");
    Store::new(&root, &root.join("reviews"), "docs")
        .update(|r| r.add(None, 1))
        .unwrap();
    while next_event(&mut events).await.0 != "review" {}
    assert!(running.get("/review").await.contains(r#""turn":"draft""#));
    tokio::time::sleep(SETTLE + Duration::from_millis(500)).await;
    assert_eq!(running.fake.builds.load(Ordering::SeqCst), builds);
    running.stop().await;
}
