//! HTTP routes of the widget server. Pages are plain files embedded at build time.

use std::convert::Infallible;
use std::net::TcpListener;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HOST};
use axum::http::{HeaderName, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use futures_util::stream::{self, Stream};
use serde::Serialize;
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;

use super::WidgetConfig;
use crate::events::EventBus;

const PAGE_HTML: &str = include_str!("../../widgets/widget.html");
const PAGE_CSS: &str = include_str!("../../widgets/widget.css");
const PAGE_JS: &str = include_str!("../../widgets/widget.js");
const CONFIG_EVENT: &str = "config";
const OVERLAY_EVENT: &str = "overlay";
const ALLOWED_HOST_NAMES: [&str; 2] = ["127.0.0.1", "localhost"];
/// Makes an OBS browser source pick up new pages after the app is updated.
const NO_CACHE: (HeaderName, &str) = (CACHE_CONTROL, "no-cache");

#[derive(Clone)]
pub struct ServerState {
    pub bus: Arc<EventBus>,
    pub config: watch::Sender<WidgetConfig>,
    pub overlay_locked: watch::Sender<bool>,
}

pub async fn serve(listener: TcpListener, state: ServerState) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    axum::serve(listener, router(state)).await
}

fn router(state: ServerState) -> Router {
    Router::new()
        .route("/widget/chat", get(page))
        .route("/widget/alerts", get(page))
        .route("/widget/goal", get(page))
        .route("/widget/all", get(page))
        .route("/assets/widget.css", get(style_sheet))
        .route("/assets/widget.js", get(script))
        .route("/stream", get(combined))
        .route("/events", get(events))
        .route("/config", get(config))
        .layer(middleware::from_fn(require_local_host))
        .with_state(state)
}

/// Stops another website from reading the streams by pointing its own host name at 127.0.0.1.
async fn require_local_host(request: Request, next: Next) -> Response {
    let host = request.headers().get(HOST).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _port)| name);
    if !ALLOWED_HOST_NAMES.contains(&name) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

/// Every widget route serves the same page; the script picks the layout from the path.
async fn page() -> impl IntoResponse {
    ([NO_CACHE], Html(PAGE_HTML))
}

async fn style_sheet() -> impl IntoResponse {
    ([(CONTENT_TYPE, "text/css; charset=utf-8"), NO_CACHE], PAGE_CSS)
}

async fn script() -> impl IntoResponse {
    ([(CONTENT_TYPE, "text/javascript; charset=utf-8"), NO_CACHE], PAGE_JS)
}

fn sse(stream: impl Stream<Item = Result<Event, Infallible>> + Send + 'static) -> Response {
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

fn json_event(name: Option<&'static str>, payload: &impl Serialize) -> Event {
    let event = Event::default().data(serde_json::to_string(payload).unwrap_or_default());
    match name {
        Some(name) => event.event(name),
        None => event,
    }
}

fn live_events(bus: &EventBus) -> impl Stream<Item = Result<Event, Infallible>> + Send + use<> {
    stream::unfold(bus.subscribe(), |mut receiver| async move {
        loop {
            match receiver.recv().await {
                Ok(event) => return Some((Ok(json_event(None, &event)), receiver)),
                // A slow page skips what it missed and carries on with newer events.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    })
}

async fn events(State(state): State<ServerState>) -> Response {
    sse(live_events(&state.bus))
}

/// Emits the current value at once, then again after every change.
fn watch_events<T, P>(
    receiver: watch::Receiver<T>,
    name: &'static str,
    to_payload: fn(&T) -> P,
) -> impl Stream<Item = Result<Event, Infallible>> + Send
where
    T: Send + Sync + 'static,
    P: Serialize + Send,
{
    stream::unfold((receiver, true), move |(mut receiver, is_first)| async move {
        if !is_first && receiver.changed().await.is_err() {
            return None;
        }
        let payload = to_payload(&receiver.borrow_and_update());
        Some((Ok(json_event(Some(name), &payload)), (receiver, false)))
    })
}

fn settings(state: &ServerState) -> impl Stream<Item = Result<Event, Infallible>> + Send + use<> {
    let configs = watch_events(state.config.subscribe(), CONFIG_EVENT, WidgetConfig::clone);
    let locks = watch_events(state.overlay_locked.subscribe(), OVERLAY_EVENT, |locked| json!({ "locked": locked }));
    stream::select(configs, locks)
}

async fn config(State(state): State<ServerState>) -> Response {
    sse(settings(&state))
}

/// Settings and live events on one connection. A browser allows only six
/// connections to this server, shared by every widget page in OBS, so each
/// page must hold no more than one.
async fn combined(State(state): State<ServerState>) -> Response {
    sse(stream::select(settings(&state), live_events(&state.bus)))
}
