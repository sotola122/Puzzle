//! The HTTP side of `puzzle review`: the page with the comments, and the changes to them.
//!
//! The server is on the loopback interface, where every page in the browser can send requests.
//! A change therefore needs a token that only the page itself knows, and an `Origin` that is
//! this machine.

use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use puzzle_config::{Target, Workspace};
use puzzle_diag::{Diagnostics, Severity};
use puzzle_html::PageText;
use puzzle_review::anchor::SelectionError;
use puzzle_review::{Anchor, Comment, CommentError, Review, Store, now};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};

use crate::page::{self, ReviewConfig};
use crate::server::{Shared, events, is_loopback_host, local_host_only, no_store};

/// The header of the token.
const TOKEN: &str = "x-puzzle-token";

/// A problem `puzzle lint` found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    #[serde(serialize_with = "severity_word")]
    pub severity: Severity,
    pub rule: String,
    pub message: String,
    /// Relative to the workspace; empty when the problem is in no file.
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature serde calls"
)]
fn severity_word<S: Serializer>(severity: &Severity, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    })
}

/// Lints the sources of a target.
pub type Lint = Arc<dyn Fn(&Workspace, &Target) -> Vec<Finding> + Send + Sync>;

/// What a review needs besides the preview.
pub(crate) struct Settings {
    pub store: Store,
    pub lint: Lint,
    pub token: String,
}

/// The state of a running review.
pub(crate) struct Reviewing {
    pub store: Store,
    lint: Lint,
    token: String,
    shared: Arc<Shared>,
    /// The findings, and the build whose sources they are about.
    findings: Mutex<(u64, Vec<Finding>)>,
}

impl Reviewing {
    pub fn new(settings: Settings, shared: Arc<Shared>) -> Arc<Self> {
        Arc::new(Self {
            store: settings.store,
            lint: settings.lint,
            token: settings.token,
            shared,
            findings: Mutex::default(),
        })
    }

    /// Lints the sources of the latest build on a thread of its own: the page is shown before
    /// the findings are there.
    pub fn lint(self: Arc<Self>, workspace: Arc<Workspace>, target: String) {
        let generation = self.shared.snapshot().generation;
        tokio::task::spawn_blocking(move || {
            let Some(target) = workspace.targets.iter().find(|t| t.id == target) else {
                return;
            };
            let found = (self.lint)(&workspace, target);
            {
                let mut findings = self.findings.lock().unwrap_or_else(PoisonError::into_inner);
                if generation < findings.0 {
                    return;
                }
                *findings = (generation, found);
            }
            self.shared.review_changed();
        });
    }

    /// Runs `change` on the comments, away from the threads of the server.
    async fn change<T: Send + 'static>(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Review) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        let this = self.clone();
        tokio::task::spawn_blocking(move || this.store.update(change))
            .await
            .map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .map_err(Failure::from)
    }

    /// [`Reviewing::change`] for one that a comment can refuse.
    async fn edit(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Review) -> Result<(), CommentError> + Send + 'static,
    ) -> Result<StatusCode, Failure> {
        self.change(change).await??;
        Ok(StatusCode::NO_CONTENT)
    }
}

/// An answer that is not a success, with its reason as text.
struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

impl From<Diagnostics> for Failure {
    fn from(diagnostics: Diagnostics) -> Self {
        let messages: Vec<String> = diagnostics
            .iter()
            .map(|d| format!("[{}] {}", d.code, d.message))
            .collect();
        Failure(StatusCode::INTERNAL_SERVER_ERROR, messages.join("\n"))
    }
}

impl From<CommentError> for Failure {
    fn from(error: CommentError) -> Self {
        let (status, message) = match error {
            CommentError::Missing => (StatusCode::NOT_FOUND, "the comment does not exist"),
            CommentError::Resolved => (StatusCode::CONFLICT, "the comment is resolved"),
            CommentError::Unsent => (StatusCode::CONFLICT, "the comment has an unsent draft"),
        };
        Failure(status, message.to_owned())
    }
}

type App = State<Arc<Reviewing>>;

pub(crate) fn router(review: Arc<Reviewing>) -> Router {
    let stream = Router::new()
        .route("/events", get(events))
        .with_state(review.shared.clone());
    Router::new()
        .route("/", get(index))
        .route("/review", get(read))
        .route("/review/comments", post(create))
        .route(
            "/review/comments/{id}/draft",
            put(write_draft).delete(drop_draft),
        )
        .route("/review/comments/{id}/resolved", post(resolve))
        .route("/review/submit", post(submit))
        .layer(middleware::from_fn_with_state(
            review.clone(),
            own_page_only,
        ))
        .with_state(review)
        .merge(stream)
        .layer(middleware::from_fn(local_host_only))
}

/// Refuses a change that does not come from the page this server sent.
async fn own_page_only(State(review): App, request: Request, next: Next) -> Response {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if reads || (has_token(request.headers(), &review.token) && is_own_origin(request.headers())) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

fn has_token(headers: &HeaderMap, token: &str) -> bool {
    headers
        .get(TOKEN)
        .is_some_and(|sent| sent.as_bytes() == token.as_bytes())
}

fn is_own_origin(headers: &HeaderMap) -> bool {
    headers.get(header::ORIGIN).is_none_or(|origin| {
        origin
            .to_str()
            .ok()
            .and_then(|origin| origin.strip_prefix("http://"))
            .is_some_and(is_loopback_host)
    })
}

async fn index(State(review): App) -> Response {
    let snapshot = review.shared.snapshot().clone();
    let title = &review.shared.title;
    let body = match &snapshot.page {
        Some((text, page)) => page::inject_review(
            &page.html,
            &snapshot.banner,
            &ReviewConfig {
                target: title,
                generation: snapshot.generation,
                text: *text,
                token: &review.token,
            },
        ),
        None => page::placeholder_page(title, snapshot.generation, &snapshot.banner),
    };
    no_store(Html(body))
}

/// A comment as the page gets it: as it is kept, with whose turn it is and where it is now.
fn shown(comment: &Comment, text: Option<&PageText>) -> Value {
    let range = comment
        .anchor
        .as_ref()
        .zip(text)
        .and_then(|(anchor, text)| anchor.range(text));
    let mut value = json!(comment);
    value["turn"] = json!(comment.turn());
    value["start"] = json!(range.map(|r| r.0));
    value["end"] = json!(range.map(|r| r.1));
    value
}

async fn read(State(review): App) -> Result<Response, Failure> {
    let answer = tokio::task::spawn_blocking(move || {
        let page = review.shared.snapshot().page.clone();
        let text = page.as_ref().map(|(_, page)| &page.text);
        let comments: Vec<Value> = review
            .store
            .read()?
            .comments
            .iter()
            .map(|comment| shown(comment, text))
            .collect();
        let findings = &review
            .findings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1;
        Ok::<_, Diagnostics>(json!({
            "generation": page.as_ref().map(|(generation, _)| generation),
            "length": text.map(|text| text.text.len()),
            "comments": comments,
            "findings": findings,
        }))
    })
    .await
    .map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(no_store(Json(answer)))
}

/// The selected text, as the page sees it. Nothing at all is the whole document.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    generation: u64,
    start: usize,
    end: usize,
    quote: String,
}

/// Starts a thread. The page has to be of the latest text, and the text at the offsets the one
/// the reviewer saw; it is loaded again otherwise.
async fn create(State(review): App, Json(body): Json<Value>) -> Result<Response, Failure> {
    let page = review.shared.snapshot().page.clone();
    let anchor = if body.as_object().is_some_and(serde_json::Map::is_empty) {
        None
    } else {
        let selection: Selection = serde_json::from_value(body)
            .map_err(|e| Failure(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
        Some(anchor(
            page.as_ref().map(|(g, page)| (*g, &page.text)),
            &selection,
        )?)
    };
    let comment = review
        .change(move |review| {
            let id = review.add(anchor, now());
            review.comments.iter().find(|c| c.id == id).cloned()
        })
        .await?;
    let text = page.as_ref().map(|(_, page)| &page.text);
    let answer = comment.map(|comment| shown(&comment, text));
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

fn anchor(page: Option<(u64, &PageText)>, selection: &Selection) -> Result<Anchor, Failure> {
    let stale = || {
        Failure(
            StatusCode::CONFLICT,
            "the page is not up to date".to_owned(),
        )
    };
    let text = match page {
        Some((generation, text)) if generation == selection.generation => text,
        _ => return Err(stale()),
    };
    let anchor = Anchor::create(text, selection.start, selection.end).map_err(|e| {
        let reason = match e {
            SelectionError::Empty => "the selection has no text",
            SelectionError::TooLong => "the selection is too long",
        };
        Failure(StatusCode::UNPROCESSABLE_ENTITY, reason.to_owned())
    })?;
    let selected = &text.text[selection.start..selection.end];
    if selection.quote.encode_utf16().ne(selected.iter().copied()) {
        return Err(stale());
    }
    Ok(anchor)
}

#[derive(Debug, Deserialize)]
struct Draft {
    body: String,
}

async fn write_draft(
    State(review): App,
    Path(id): Path<u64>,
    Json(draft): Json<Draft>,
) -> Result<StatusCode, Failure> {
    review
        .edit(move |review| review.write_draft(id, &draft.body, now()))
        .await
}

async fn drop_draft(State(review): App, Path(id): Path<u64>) -> Result<StatusCode, Failure> {
    review.edit(move |review| review.drop_draft(id)).await
}

#[derive(Debug, Deserialize)]
struct Resolved {
    resolved: bool,
}

async fn resolve(
    State(review): App,
    Path(id): Path<u64>,
    Json(body): Json<Resolved>,
) -> Result<StatusCode, Failure> {
    review
        .edit(move |review| review.set_resolved(id, body.resolved))
        .await
}

async fn submit(State(review): App) -> Result<StatusCode, Failure> {
    review.change(|review| review.submit(now())).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests;
