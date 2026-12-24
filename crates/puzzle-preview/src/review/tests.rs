use super::*;
use crate::builder::{Outcome, ReviewPage};
use axum::body::Body;
use axum::http::Request as HttpRequest;
use http_body_util::BodyExt;
use tower::ServiceExt;

const HTML: &str = "<html><body><main class=\"doc-body\">\
<h2 data-src=\"docs/src/index.md:3-3\">概要</h2>\
<p data-src=\"docs/src/index.md:5-5\">送る間隔は60秒とする。</p>\
</main></body></html>";

struct App {
    dir: tempfile::TempDir,
    router: Router,
    shared: Arc<Shared>,
    review: Arc<Reviewing>,
}

impl App {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let shared = Shared::new("docs");
        let review = Reviewing::new(
            Settings {
                store: Store::new(dir.path(), &dir.path().join("reviews"), "docs"),
                lint: Arc::new(|_, _| Vec::new()),
                token: "secret".into(),
            },
            shared.clone(),
        );
        let app = Self {
            router: router(review.clone()),
            dir,
            shared,
            review,
        };
        app.publish(HTML);
        app
    }

    fn publish(&self, html: &str) {
        let text = puzzle_html::page_text(html).unwrap();
        self.review.store.update(|r| r.track(&text)).unwrap();
        let outcome = Outcome {
            page: Some(Arc::new(ReviewPage {
                html: html.to_owned(),
                text,
            })),
            ..Outcome::default()
        };
        self.shared.publish(&outcome, self.dir.path());
    }

    async fn send(&self, request: HttpRequest<Body>) -> (StatusCode, String) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// A request as the page sends it.
    async fn call(&self, method: Method, path: &str, body: Value) -> (StatusCode, String) {
        self.send(request(method, path, &body, &[(TOKEN, "secret")]))
            .await
    }

    async fn state(&self) -> Value {
        let (status, body) = self.call(Method::GET, "/review", json!({})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }
}

fn request(
    method: Method,
    path: &str,
    body: &Value,
    headers: &[(&str, &str)],
) -> HttpRequest<Body> {
    let mut builder = HttpRequest::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "127.0.0.1:8000")
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

fn selection(generation: u64) -> Value {
    json!({"selection": {"generation": generation, "start": 2, "end": 10, "quote": "送る間隔は60秒"}})
}

#[tokio::test]
async fn a_comment_goes_through_draft_submit_and_resolve() {
    let app = App::new();
    let (status, body) = app
        .call(Method::POST, "/review/comments", selection(1))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let created: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(created["turn"], "draft");
    assert_eq!(
        (created["start"].as_u64(), created["end"].as_u64()),
        (Some(2), Some(10))
    );
    assert_eq!(created["anchor"]["heading"], "概要");
    assert_eq!(
        created["anchor"]["sources"],
        json!([{"file": "docs/src/index.md", "first": 5, "last": 5}])
    );

    let (status, _) = app
        .call(
            Method::PUT,
            "/review/comments/1/draft",
            json!({"body": "理由は？"}),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let resolve = |resolved: bool| {
        app.call(
            Method::POST,
            "/review/comments/1/resolved",
            json!({ "resolved": resolved }),
        )
    };
    assert_eq!(resolve(true).await.0, StatusCode::CONFLICT);
    let (status, _) = app.call(Method::POST, "/review/submit", json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(app.state().await["comments"][0]["turn"], "agent");
    assert_eq!(resolve(true).await.0, StatusCode::NO_CONTENT);
    let (status, _) = app
        .call(
            Method::PUT,
            "/review/comments/1/draft",
            json!({"body": "x"}),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(app.state().await["comments"][0]["turn"], "done");
}

#[tokio::test]
async fn a_comment_on_the_document_and_a_dropped_draft() {
    let app = App::new();
    let (status, _) = app.call(Method::POST, "/review/comments", json!({})).await;
    assert_eq!(status, StatusCode::CREATED);
    let state = app.state().await;
    assert_eq!(state["comments"][0]["anchor"], Value::Null);
    assert_eq!(state["comments"][0]["start"], Value::Null);
    let (status, _) = app
        .call(Method::DELETE, "/review/comments/1/draft", json!({}))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(app.state().await["comments"], json!([]));
    let (status, _) = app
        .call(Method::DELETE, "/review/comments/1/draft", json!({}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_selection_that_is_not_the_text_of_the_server_is_refused() {
    let app = App::new();
    app.publish(&HTML.replace("60秒", "30秒"));
    let post = |body: Value| app.call(Method::POST, "/review/comments", body);
    assert_eq!(post(selection(1)).await.0, StatusCode::CONFLICT);
    // The right build and another text.
    assert_eq!(post(selection(2)).await.0, StatusCode::CONFLICT);
    let blank = json!({"selection": {"generation": 2, "start": 3, "end": 3, "quote": ""}});
    assert_eq!(post(blank).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let outside = json!({"selection": {"generation": 2, "start": 3, "end": 9000, "quote": "x"}});
    assert_eq!(post(outside).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    for wrong in [json!({"start": 1}), json!({"selection": {"start": 1}})] {
        assert_eq!(post(wrong).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(app.state().await["comments"], json!([]));

    // A failed build leaves the text, so its page still takes comments.
    let failure = puzzle_diag::Diagnostic::new("E_DOC_PARSE", "x");
    app.shared
        .publish(&Outcome::failed(failure.into()), app.dir.path());
    let mut body = selection(2);
    body["selection"]["quote"] = json!("送る間隔は30秒");
    assert_eq!(post(body).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn only_the_page_of_this_server_can_change_something() {
    let app = App::new();
    let draft = "/review/comments/1/draft";
    let body = json!({"body": "x"});
    for headers in [
        &[][..],
        &[(TOKEN, "guess")],
        &[(TOKEN, "secret"), ("origin", "http://evil.example")],
        &[(TOKEN, "secret"), ("origin", "https://127.0.0.1:8000")],
        &[(TOKEN, "secret"), ("origin", "null")],
    ] {
        let (status, _) = app.send(request(Method::PUT, draft, &body, headers)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{headers:?}");
    }
    let own = [(TOKEN, "secret"), ("origin", "http://127.0.0.1:8000")];
    let (status, _) = app.send(request(Method::PUT, draft, &body, &own)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for path in ["/", "/review", "/events"] {
        let request = HttpRequest::get(path)
            .header(header::HOST, "evil.example")
            .body(Body::empty())
            .unwrap();
        assert_eq!(app.send(request).await.0, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn the_page_has_the_panel_and_there_is_no_pdf() {
    let app = App::new();
    let (status, page) = app.call(Method::GET, "/", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("puzzle-review-config"));
    assert!(page.contains("\"token\":\"secret\""));
    let (status, _) = app.call(Method::GET, "/pdf", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let state = app.state().await;
    assert_eq!(state["generation"], 1);
    assert_eq!(state["length"], 14);
}

#[tokio::test]
async fn a_broken_comment_file_is_reported_and_kept() {
    let app = App::new();
    std::fs::write(app.review.store.path(), "{").unwrap();
    let (status, body) = app.call(Method::GET, "/review", json!({})).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains("E_REVIEW_STORE"), "{body}");
}
