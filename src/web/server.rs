use super::render::WebRenderOptions;
use super::render::{FONTAWESOME_WOFF2, HTMX_JS, WEB_CSS, WEB_JS};
use super::session::EventInput;
use super::SharedSession;
use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            [(
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            )],
            self.message,
        )
            .into_response()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum WebAsset {
    Css,
    Js,
    Htmx,
    Font,
}

impl WebAsset {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Css => "tinyui_web.css",
            Self::Js => "tinyui_web.js",
            Self::Htmx => "htmx.min.js",
            Self::Font => "tinyui_fontawesome.woff2",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Css => "text/css; charset=utf-8",
            Self::Js | Self::Htmx => "application/javascript; charset=utf-8",
            Self::Font => "font/woff2",
        }
    }

    pub fn embedded(self) -> &'static [u8] {
        match self {
            Self::Css => WEB_CSS.as_bytes(),
            Self::Js => WEB_JS.as_bytes(),
            Self::Htmx => HTMX_JS.as_bytes(),
            Self::Font => FONTAWESOME_WOFF2,
        }
    }
}

pub fn asset_response(asset: WebAsset, asset_dir: Option<&FsPath>) -> Response {
    let bytes = match asset_dir {
        Some(directory) => std::fs::read(directory.join(asset.file_name()))
            .unwrap_or_else(|_| asset.embedded().to_vec()),
        None => asset.embedded().to_vec(),
    };
    (
        [
            (header::CONTENT_TYPE, asset.content_type()),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response()
}

fn html_response(html: String, revision: Option<u64>) -> Response {
    let mut response = (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response();
    if let Some(revision) = revision {
        if let Ok(value) = HeaderValue::from_str(&revision.to_string()) {
            response
                .headers_mut()
                .insert(HeaderName::from_static("x-tinyui-revision"), value);
        }
    }
    response
}

fn json_response(body: Value) -> Response {
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

pub async fn parse_payload(request: Request) -> Result<HashMap<String, String>, ApiError> {
    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = axum::body::to_bytes(request.into_body(), 1024 * 1024)
        .await
        .map_err(|error| ApiError::bad_request(format!("Could not read request body: {error}")))?;
    if bytes.is_empty() {
        return Ok(HashMap::new());
    }
    if content_type.contains("application/json") {
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|error| ApiError::bad_request(format!("Invalid JSON body: {error}")))?;
        let object = value
            .as_object()
            .ok_or_else(|| ApiError::bad_request("JSON body must be an object"))?;
        let mut payload = HashMap::new();
        for (key, value) in object {
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Bool(flag) => flag.to_string(),
                Value::Number(number) => number.to_string(),
                Value::Null => continue,
                other => other.to_string(),
            };
            payload.insert(key.clone(), text);
        }
        Ok(payload)
    } else {
        serde_urlencoded::from_bytes::<HashMap<String, String>>(&bytes)
            .map_err(|error| ApiError::bad_request(format!("Invalid form body: {error}")))
    }
}

pub async fn index_response(
    session: &SharedSession,
    opts: &WebRenderOptions,
) -> Result<Response, ApiError> {
    let guard = session.read().await;
    let html = guard.render_page(opts).map_err(ApiError::internal)?;
    let revision = guard.version();
    drop(guard);
    Ok(html_response(html, Some(revision)))
}

pub async fn event_response(
    session: &SharedSession,
    opts: &WebRenderOptions,
    request: Request,
) -> Result<Response, ApiError> {
    let payload = parse_payload(request).await?;
    let widget = payload
        .get("widget")
        .or_else(|| payload.get("widget_id"))
        .cloned()
        .ok_or_else(|| ApiError::bad_request("Missing 'widget'"))?;
    let event = payload
        .get("event")
        .cloned()
        .ok_or_else(|| ApiError::bad_request("Missing 'event'"))?;
    let value = match payload
        .get("value")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(
            raw.parse::<i64>()
                .map_err(|_| ApiError::bad_request(format!("Invalid integer value '{raw}'")))?,
        ),
        None => None,
    };
    let checked = match payload
        .get("checked")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(
            parse_bool(raw)
                .ok_or_else(|| ApiError::bad_request(format!("Invalid boolean value '{raw}'")))?,
        ),
        None => None,
    };

    let mut guard = session.write().await;
    let outcome = guard
        .submit_event(EventInput {
            widget,
            event,
            value,
            checked,
        })
        .await
        .map_err(ApiError::bad_request)?;
    let mut html = guard
        .render_widget_fragment(&outcome.primary_widget_id, false, opts)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Widget not found"))?;
    for widget_id in outcome
        .changed_widgets
        .iter()
        .filter(|widget_id| *widget_id != &outcome.primary_widget_id)
    {
        if let Some(fragment) = guard
            .render_widget_fragment(widget_id, true, opts)
            .map_err(ApiError::internal)?
        {
            html.push('\n');
            html.push_str(&fragment);
        }
    }
    let revision = outcome.revision;
    drop(guard);
    Ok(html_response(html, Some(revision)))
}

pub async fn set_response(
    session: &SharedSession,
    opts: &WebRenderOptions,
    symbol: &str,
    request: Request,
) -> Result<Response, ApiError> {
    let args = parse_payload(request).await?;
    let mut guard = session.write().await;
    let outcome = guard
        .apply_setter(symbol, &args)
        .map_err(ApiError::bad_request)?;
    let html = guard
        .render_widget_fragment(&outcome.widget_id, false, opts)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Widget not found"))?;
    let revision = outcome.revision;
    drop(guard);
    Ok(html_response(html, Some(revision)))
}

pub async fn widget_response(
    session: &SharedSession,
    opts: &WebRenderOptions,
    widget_id: &str,
) -> Result<Response, ApiError> {
    let guard = session.read().await;
    let html = guard
        .render_widget_fragment(widget_id, false, opts)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("Unknown widget '{widget_id}'")))?;
    let revision = guard.version();
    drop(guard);
    Ok(html_response(html, Some(revision)))
}

pub async fn state_response(session: &SharedSession) -> Result<Response, ApiError> {
    let guard = session.read().await;
    Ok(json_response(guard.snapshot_json()))
}

pub async fn events_response(
    session: &SharedSession,
    since: Option<u64>,
) -> Result<Response, ApiError> {
    let guard = session.read().await;
    Ok(json_response(guard.events_json(since)))
}

pub async fn screen_response(
    session: &SharedSession,
    opts: &WebRenderOptions,
    request: Request,
) -> Result<Response, ApiError> {
    let payload = parse_payload(request).await?;
    let screen = payload
        .get("screen")
        .or_else(|| payload.get("screen_id"))
        .cloned()
        .ok_or_else(|| ApiError::bad_request("Missing 'screen'"))?;
    let mut guard = session.write().await;
    let revision = guard
        .set_active_screen(&screen)
        .map_err(ApiError::bad_request)?;
    let html = guard.render_stage(opts).map_err(ApiError::internal)?;
    drop(guard);
    Ok(html_response(html, Some(revision)))
}

#[derive(Clone)]
struct WebServerState {
    session: SharedSession,
    opts: WebRenderOptions,
    asset_dir: Option<PathBuf>,
}

async fn index_handler(State(state): State<WebServerState>) -> Result<Response, ApiError> {
    index_response(&state.session, &state.opts).await
}

async fn event_handler(
    State(state): State<WebServerState>,
    request: Request,
) -> Result<Response, ApiError> {
    event_response(&state.session, &state.opts, request).await
}

async fn set_handler(
    State(state): State<WebServerState>,
    Path(symbol): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    set_response(&state.session, &state.opts, &symbol, request).await
}

async fn widget_handler(
    State(state): State<WebServerState>,
    Path(widget_id): Path<String>,
) -> Result<Response, ApiError> {
    widget_response(&state.session, &state.opts, &widget_id).await
}

async fn state_handler(State(state): State<WebServerState>) -> Result<Response, ApiError> {
    state_response(&state.session).await
}

async fn events_handler(
    State(state): State<WebServerState>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let since = match query
        .get("since")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(
            raw.parse::<u64>()
                .map_err(|_| ApiError::bad_request(format!("Invalid revision '{raw}'")))?,
        ),
        None => None,
    };
    events_response(&state.session, since).await
}

async fn screen_handler(
    State(state): State<WebServerState>,
    request: Request,
) -> Result<Response, ApiError> {
    screen_response(&state.session, &state.opts, request).await
}

async fn css_handler(State(state): State<WebServerState>) -> Response {
    asset_response(WebAsset::Css, state.asset_dir.as_deref())
}

async fn js_handler(State(state): State<WebServerState>) -> Response {
    asset_response(WebAsset::Js, state.asset_dir.as_deref())
}

async fn htmx_handler(State(state): State<WebServerState>) -> Response {
    asset_response(WebAsset::Htmx, state.asset_dir.as_deref())
}

async fn font_handler(State(state): State<WebServerState>) -> Response {
    asset_response(WebAsset::Font, state.asset_dir.as_deref())
}

async fn health_handler() -> &'static str {
    "ok"
}

pub fn standalone_router(
    session: SharedSession,
    opts: WebRenderOptions,
    asset_dir: Option<PathBuf>,
) -> Router {
    let state = WebServerState {
        session,
        opts,
        asset_dir,
    };
    Router::new()
        .route("/", get(index_handler))
        .route("/healthz", get(health_handler))
        .route("/tinyui_web.css", get(css_handler))
        .route("/tinyui_web.js", get(js_handler))
        .route("/htmx.min.js", get(htmx_handler))
        .route("/tinyui_fontawesome.woff2", get(font_handler))
        .route("/api/tinyui/event", post(event_handler))
        .route("/api/tinyui/set/{symbol}", post(set_handler))
        .route("/api/tinyui/widgets/{widget_id}", get(widget_handler))
        .route("/api/tinyui/state", get(state_handler))
        .route("/api/tinyui/events", get(events_handler))
        .route("/api/tinyui/screen", post(screen_handler))
        .with_state(state)
}

pub async fn serve(
    session: SharedSession,
    opts: WebRenderOptions,
    asset_dir: Option<PathBuf>,
    host: &str,
    port: u16,
) -> Result<(), String> {
    let app = standalone_router(session, opts, asset_dir);
    let address = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not bind web server on {address}: {error}"))?;
    println!("TinyUI web target: http://{address}");
    axum::serve(listener, app)
        .await
        .map_err(|error| format!("Web server error: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, Screen};
    use crate::web::WebSession;
    use axum::body::Body;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    fn post_request(content_type: &str, body: impl Into<Body>) -> Request {
        Request::builder()
            .method("POST")
            .uri("/api/tinyui/event")
            .header(header::CONTENT_TYPE, content_type)
            .body(body.into())
            .unwrap()
    }

    fn shared(project: Project) -> SharedSession {
        Arc::new(RwLock::new(WebSession::new(project).unwrap()))
    }

    async fn body_text(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[tokio::test]
    async fn parses_form_json_and_empty_payloads() {
        let form = parse_payload(post_request(
            "application/x-www-form-urlencoded; charset=utf-8",
            "widget=button_1&event=clicked&value=12&checked=true",
        ))
        .await
        .unwrap();
        assert_eq!(form.get("widget").map(String::as_str), Some("button_1"));
        assert_eq!(form.get("event").map(String::as_str), Some("clicked"));
        assert_eq!(form.get("value").map(String::as_str), Some("12"));
        assert_eq!(form.get("checked").map(String::as_str), Some("true"));

        let json = parse_payload(post_request(
            "application/json; charset=utf-8",
            r#"{"widget":"slider_1","event":"value_changed","value":42,"checked":true,"ignored":null}"#,
        ))
        .await
        .unwrap();
        assert_eq!(json.get("widget").map(String::as_str), Some("slider_1"));
        assert_eq!(json.get("value").map(String::as_str), Some("42"));
        assert_eq!(json.get("checked").map(String::as_str), Some("true"));
        assert!(!json.contains_key("ignored"));

        let empty = parse_payload(post_request("application/x-www-form-urlencoded", ""))
            .await
            .unwrap();
        assert!(empty.is_empty());
    }

    #[tokio::test]
    async fn rejects_malformed_json_payloads_with_bad_request() {
        let invalid_json = parse_payload(post_request(
            "application/json",
            r#"{"widget":"button_1","value":12}"#.to_string() + "trailing",
        ))
        .await;
        assert_eq!(invalid_json.unwrap_err().status, StatusCode::BAD_REQUEST);

        let non_object = parse_payload(post_request("application/json", "[1,2,3]"))
            .await
            .unwrap_err();
        assert_eq!(non_object.status, StatusCode::BAD_REQUEST);
        assert!(non_object.message.contains("must be an object"));
    }

    #[tokio::test]
    async fn event_and_setter_responses_return_fragments_and_revision_headers() {
        let session = shared(Project::default());
        let opts = WebRenderOptions::preview();

        let clicked = event_response(
            &session,
            &opts,
            post_request(
                "application/x-www-form-urlencoded",
                serde_urlencoded::to_string([("widget", "button_1"), ("event", "clicked")])
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(clicked.status(), StatusCode::OK);
        assert_eq!(clicked.headers().get("x-tinyui-revision").unwrap(), "1");
        assert_eq!(
            clicked.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            clicked.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        let html = body_text(clicked).await;
        assert!(html.contains("id=\"tinyui-widget-button_1\""));
        assert!(html.contains("hx-post=\"/web/api/tinyui/event\""));
        assert!(!html.contains("hx-swap-oob"));

        let set = set_response(
            &session,
            &opts,
            "tinyui_set_label_1_text",
            post_request("application/json", r#"{"text":"Updated label"}"#),
        )
        .await
        .unwrap();
        assert_eq!(set.headers().get("x-tinyui-revision").unwrap(), "2");
        let html = body_text(set).await;
        assert!(html.contains("Updated label"));
        assert!(html.contains("id=\"tinyui-widget-label_1\""));

        let widget = widget_response(&session, &opts, "label_1").await.unwrap();
        assert_eq!(widget.headers().get("x-tinyui-revision").unwrap(), "2");
        assert!(body_text(widget).await.contains("Updated label"));

        let missing = widget_response(&session, &opts, "missing").await;
        assert_eq!(missing.unwrap_err().status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn event_errors_are_reported_as_bad_requests_without_mutating_state() {
        let session = shared(Project::default());
        let opts = WebRenderOptions::exported();
        let missing_widget = event_response(
            &session,
            &opts,
            post_request("application/json", r#"{"event":"clicked"}"#),
        )
        .await
        .unwrap_err();
        assert_eq!(missing_widget.status, StatusCode::BAD_REQUEST);
        assert!(missing_widget.message.contains("Missing 'widget'"));

        let bad_value = event_response(
            &session,
            &opts,
            post_request(
                "application/json",
                r#"{"widget":"label_1","event":"clicked","value":"nope"}"#,
            ),
        )
        .await
        .unwrap_err();
        assert!(bad_value.message.contains("Invalid integer value"));

        let unsupported = event_response(
            &session,
            &opts,
            post_request(
                "application/json",
                r#"{"widget":"label_1","event":"clicked"}"#,
            ),
        )
        .await
        .unwrap_err();
        assert!(unsupported
            .message
            .contains("does not support display events"));

        let state = state_response(&session).await.unwrap();
        let state_json: Value = serde_json::from_str(&body_text(state).await).unwrap();
        assert_eq!(state_json["revision"], 0);
        assert_eq!(state_json["events"].as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn state_events_screen_and_asset_endpoints_work() {
        let mut project = Project::default();
        project.screens.push(Screen {
            id: "settings".into(),
            name: "Settings".into(),
            widgets: Vec::new(),
        });
        let session = shared(project);
        let opts = WebRenderOptions::exported();

        event_response(
            &session,
            &opts,
            post_request(
                "application/json",
                r#"{"widget":"button_1","event":"clicked"}"#,
            ),
        )
        .await
        .unwrap();
        let state = state_response(&session).await.unwrap();
        let state_json: Value = serde_json::from_str(&body_text(state).await).unwrap();
        assert_eq!(state_json["revision"], 1);
        assert_eq!(state_json["events"].as_array().unwrap().len(), 1);

        let events = events_response(&session, Some(0)).await.unwrap();
        let events_json: Value = serde_json::from_str(&body_text(events).await).unwrap();
        assert_eq!(events_json["events"].as_array().unwrap().len(), 1);
        let stale = events_response(&session, Some(1)).await.unwrap();
        let stale_json: Value = serde_json::from_str(&body_text(stale).await).unwrap();
        assert!(stale_json["events"].as_array().unwrap().is_empty());

        let screen = screen_response(
            &session,
            &opts,
            post_request("application/x-www-form-urlencoded", "screen=settings"),
        )
        .await
        .unwrap();
        assert_eq!(screen.headers().get("x-tinyui-revision").unwrap(), "2");
        let html = body_text(screen).await;
        assert!(html.contains("data-tinyui-screen=\"settings\""));
        assert!(html.contains("data-tinyui-active-screen=\"settings\""));

        let invalid_screen = screen_response(
            &session,
            &opts,
            post_request("application/json", r#"{"screen":"missing"}"#),
        )
        .await
        .unwrap_err();
        assert_eq!(invalid_screen.status, StatusCode::BAD_REQUEST);

        let css = asset_response(WebAsset::Css, Some(FsPath::new("/nonexistent-assets")));
        assert_eq!(
            css.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/css; charset=utf-8"
        );
        let css_text = body_text(css).await;
        assert!(css_text.contains("@font-face"));
        assert_eq!(WebAsset::Js.file_name(), "tinyui_web.js");
        assert_eq!(
            WebAsset::Htmx.content_type(),
            "application/javascript; charset=utf-8"
        );
    }
}
