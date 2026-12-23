//! The HTTP side: `/` (the page), `/pdf`, `/events` (live reload).
//!
//! The server never builds. It shows the latest [`Snapshot`], which the build
//! loop replaces after each build, and tells open pages about the change.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use puzzle_diag::Diagnostics;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

use crate::builder::{Outcome, ReviewPage};
use crate::page;

/// What a page needs to be served.
#[derive(Debug, Clone, Default)]
pub(crate) struct Snapshot {
    /// Counts finished builds. A page carries the number it was made from; a
    /// page that learns of a later one reloads.
    pub generation: u64,
    /// The last output that came from a successful build.
    pdf: Option<PathBuf>,
    html: Option<PathBuf>,
    /// The page of the review with the build it came from. A failed build
    /// after it does not change its text.
    pub page: Option<(u64, Arc<ReviewPage>)>,
    /// The banner element for the latest build.
    pub banner: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Notice {
    Reload {
        generation: u64,
    },
    Failed {
        generation: u64,
        banner: String,
    },
    /// The comments or the lint findings of a review changed.
    Review,
}

pub(crate) struct Shared {
    snapshot: Mutex<Snapshot>,
    notices: broadcast::Sender<Notice>,
    pub title: String,
}

impl Shared {
    pub fn new(title: impl Into<String>) -> Arc<Self> {
        let (notices, _) = broadcast::channel(16);
        Arc::new(Self {
            snapshot: Mutex::new(Snapshot {
                banner: page::banner(&Diagnostics::new(), Path::new("")),
                ..Snapshot::default()
            }),
            notices,
            title: title.into(),
        })
    }

    pub fn snapshot(&self) -> MutexGuard<'_, Snapshot> {
        self.snapshot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a finished build and tells the open pages. A failed build keeps
    /// the last good output and adds the banner.
    pub fn publish(&self, outcome: &Outcome, base: &Path) {
        let banner = page::banner(&outcome.diagnostics, base);
        let notice = {
            let mut snapshot = self.snapshot();
            snapshot.generation += 1;
            snapshot.banner.clone_from(&banner);
            let generation = snapshot.generation;
            if outcome.ok() {
                snapshot.pdf.clone_from(&outcome.pdf);
                snapshot.html.clone_from(&outcome.html);
                snapshot.page = outcome.page.clone().map(|page| (generation, page));
                Notice::Reload { generation }
            } else {
                Notice::Failed { generation, banner }
            }
        };
        // No receiver is not an error: no page is open.
        let _ = self.notices.send(notice);
    }

    /// Tells the open pages to read the comments again.
    pub fn review_changed(&self) {
        let _ = self.notices.send(Notice::Review);
    }
}

pub(crate) fn router(shared: Arc<Shared>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/pdf", get(pdf))
        .route("/events", get(events))
        .layer(middleware::from_fn(local_host_only))
        .with_state(shared)
}

/// Refuses requests whose `Host` is not a loopback name. The server only
/// listens on the loopback interface, but a web page on another origin can
/// still reach it through a DNS name that resolves to 127.0.0.1; its `Host`
/// header gives it away.
pub(crate) async fn local_host_only(request: Request, next: Next) -> Response {
    let allowed = match request.headers().get(header::HOST) {
        None => true,
        Some(host) => host.to_str().is_ok_and(is_loopback_host),
    };
    if allowed {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

pub(crate) fn is_loopback_host(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    matches!(name, "localhost" | "127.0.0.1" | "::1")
}

pub(crate) fn no_store<T: IntoResponse>(body: T) -> Response {
    let mut response = body.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn index(State(shared): State<Arc<Shared>>) -> Response {
    let snapshot = shared.snapshot().clone();
    let generation = snapshot.generation;
    let banner = &snapshot.banner;
    if let Some(path) = &snapshot.html
        && let Ok(bytes) = tokio::fs::read(path).await
    {
        let html = String::from_utf8_lossy(&bytes);
        return no_store(Html(page::inject(&html, generation, banner)));
    }
    let body = if snapshot.pdf.is_some() {
        page::pdf_page(&shared.title, generation, banner)
    } else {
        page::placeholder_page(&shared.title, generation, banner)
    };
    no_store(Html(body))
}

async fn pdf(State(shared): State<Arc<Shared>>) -> Response {
    let path = shared.snapshot().pdf.clone();
    let Some(path) = path else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => no_store((
            [
                (header::CONTENT_TYPE, "application/pdf"),
                (header::CONTENT_DISPOSITION, "inline"),
            ],
            bytes,
        )),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) async fn events(
    State(shared): State<Arc<Shared>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // Subscribe first: a build that finishes between reading the generation
    // and subscribing would otherwise be missed by both.
    let receiver = shared.notices.subscribe();
    let generation = shared.snapshot().generation;
    let hello = tokio_stream::once(Ok(Event::default()
        .event("hello")
        .data(generation.to_string())));
    let notices = BroadcastStream::new(receiver).map(|notice| {
        Ok(match notice {
            Ok(Notice::Reload { generation }) => Event::default()
                .event("reload")
                .data(generation.to_string()),
            Ok(Notice::Failed { banner, .. }) => Event::default().event("failed").data(banner),
            Ok(Notice::Review) => Event::default().event("review").data("changed"),
            // Fell behind: the page cannot know what it missed.
            Err(_) => Event::default().event("reload").data("lagged"),
        })
    });
    Sse::new(hello.chain(notices)).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use http_body_util::BodyExt;
    use puzzle_diag::Diagnostic;
    use tower::ServiceExt;

    async fn get_path(app: &Router, path: &str) -> Response {
        app.clone()
            .oneshot(HttpRequest::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn text(response: Response) -> String {
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn outcome(pdf: Option<&Path>, html: Option<&Path>) -> Outcome {
        Outcome {
            pdf: pdf.map(Path::to_path_buf),
            html: html.map(Path::to_path_buf),
            ..Outcome::default()
        }
    }

    fn failure(message: &str) -> Outcome {
        Outcome::failed(Diagnostic::new("E_PDF_COMPILE", message).into())
    }

    #[tokio::test]
    async fn before_any_build_the_page_says_so() {
        let app = router(Shared::new("Doc"));
        let response = get_path(&app, "/").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = text(response).await;
        assert!(body.contains("No output yet"));
        assert!(body.contains("EventSource"));
        assert_eq!(get_path(&app, "/pdf").await.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn html_output_is_served_with_the_reload_script() {
        let dir = tempfile::tempdir().unwrap();
        let html = dir.path().join("d.html");
        let pdf = dir.path().join("d.pdf");
        std::fs::write(&html, "<html><body><h1>Hi</h1></body></html>").unwrap();
        std::fs::write(&pdf, b"%PDF-1.7 fake").unwrap();
        let shared = Shared::new("Doc");
        let app = router(shared.clone());
        shared.publish(&outcome(Some(&pdf), Some(&html)), dir.path());

        let response = get_path(&app, "/").await;
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let body = text(response).await;
        assert!(body.contains("<h1>Hi</h1>"));
        assert!(body.contains("var g=1;"));
        assert!(!body.contains("<embed"));

        let response = get_path(&app, "/pdf").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/pdf");
        assert_eq!(text(response).await, "%PDF-1.7 fake");
    }

    #[tokio::test]
    async fn without_html_the_page_embeds_the_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("d.pdf");
        std::fs::write(&pdf, b"%PDF").unwrap();
        let shared = Shared::new("Doc");
        shared.publish(&outcome(Some(&pdf), None), dir.path());
        let body = text(get_path(&router(shared), "/").await).await;
        assert!(body.contains(r#"<embed src="/pdf?v=1""#));
    }

    #[tokio::test]
    async fn a_missing_html_file_falls_back_to_the_pdf_page() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("d.pdf");
        std::fs::write(&pdf, b"%PDF").unwrap();
        let shared = Shared::new("Doc");
        shared.publish(
            &outcome(Some(&pdf), Some(&dir.path().join("gone.html"))),
            dir.path(),
        );
        let body = text(get_path(&router(shared), "/").await).await;
        assert!(body.contains("<embed"));
    }

    #[tokio::test]
    async fn a_failed_build_keeps_the_last_good_output_and_shows_the_banner() {
        let dir = tempfile::tempdir().unwrap();
        let html = dir.path().join("d.html");
        std::fs::write(&html, "<body>good</body>").unwrap();
        let shared = Shared::new("Doc");
        let app = router(shared.clone());
        shared.publish(&outcome(None, Some(&html)), dir.path());
        shared.publish(&failure("<b>bad</b>"), dir.path());

        let body = text(get_path(&app, "/").await).await;
        assert!(body.contains("good"));
        assert!(body.contains("&lt;b&gt;bad&lt;/b&gt;"));
        assert!(!body.contains("<b>bad</b>"));

        shared.publish(&outcome(None, Some(&html)), dir.path());
        let body = text(get_path(&app, "/").await).await;
        assert!(body.contains("hidden"));
        assert!(!body.contains("bad"));
    }

    #[tokio::test]
    async fn unknown_paths_are_not_found() {
        let app = router(Shared::new("Doc"));
        assert_eq!(
            get_path(&app, "/etc/passwd").await.status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn requests_for_a_foreign_host_are_refused() {
        let app = router(Shared::new("Doc"));
        let with_host = |host: &str| {
            HttpRequest::get("/")
                .header(header::HOST, host)
                .body(Body::empty())
                .unwrap()
        };
        for (host, status) in [
            ("localhost:8000", StatusCode::OK),
            ("127.0.0.1:8000", StatusCode::OK),
            ("[::1]:8000", StatusCode::OK),
            ("127.0.0.1", StatusCode::OK),
            ("evil.example:8000", StatusCode::FORBIDDEN),
            ("127.0.0.1.evil.example", StatusCode::FORBIDDEN),
        ] {
            let response = app.clone().oneshot(with_host(host)).await.unwrap();
            assert_eq!(response.status(), status, "{host}");
        }
    }

    /// Reads server-sent events until one named `name` shows up.
    async fn next_event(body: &mut Body, name: &str) -> String {
        let wanted = format!("event: {name}");
        let mut seen = String::new();
        let read = async {
            loop {
                let frame = body.frame().await.expect("stream ended").unwrap();
                if let Ok(data) = frame.into_data() {
                    seen.push_str(&String::from_utf8_lossy(&data));
                    if let Some(at) = seen.find(&wanted) {
                        let rest = &seen[at..];
                        if let Some(end) = rest.find("\n\n") {
                            return rest[..end].to_string();
                        }
                    }
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(5), read)
            .await
            .unwrap_or_else(|_| panic!("no `{name}` event; got {seen:?}"))
    }

    #[tokio::test]
    async fn events_say_hello_then_reload_after_a_successful_build() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Shared::new("Doc");
        let app = router(shared.clone());
        let response = get_path(&app, "/events").await;
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/event-stream"
        );
        let mut body = response.into_body();

        assert_eq!(
            next_event(&mut body, "hello").await,
            "event: hello\ndata: 0"
        );
        shared.publish(&outcome(None, None), dir.path());
        assert_eq!(
            next_event(&mut body, "reload").await,
            "event: reload\ndata: 1"
        );
    }

    #[tokio::test]
    async fn a_failed_build_sends_the_escaped_banner_instead_of_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Shared::new("Doc");
        let app = router(shared.clone());
        let mut body = get_path(&app, "/events").await.into_body();
        next_event(&mut body, "hello").await;

        shared.publish(&failure("a < b\nsecond line"), dir.path());
        let event = next_event(&mut body, "failed").await;
        assert!(event.contains("a &lt; b<br>second line"), "{event}");
        assert!(!event.contains("data: <b"), "{event}");
        // The banner stays on one `data:` line.
        assert_eq!(event.matches("data:").count(), 1, "{event}");
    }

    #[tokio::test]
    async fn a_page_that_connects_late_learns_the_current_generation() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Shared::new("Doc");
        shared.publish(&outcome(None, None), dir.path());
        shared.publish(&outcome(None, None), dir.path());
        let mut body = get_path(&router(shared), "/events").await.into_body();
        assert_eq!(
            next_event(&mut body, "hello").await,
            "event: hello\ndata: 2"
        );
    }
}
