use crate::model::Project;
use crate::web::{
    event_response, events_response, screen_response, set_response, state_response,
    widget_response, ApiError, WebRenderOptions, WebSession,
};
use axum::{
    extract::{Path, Query, Request, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};

#[derive(Clone)]
pub struct AppState {
    pub project_path: PathBuf,
    pub web_session: crate::web::SharedSession,
}

pub async fn index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        Html(include_str!("../templates/editor.html")),
    )
}

async fn load_project_file(path: &FsPath) -> Result<Option<Project>, (StatusCode, String)> {
    if !path.exists() {
        return Ok(None);
    }
    let content = tokio::fs::read_to_string(path)
        .await
        .map_err(internal_error)?;
    let project = serde_json::from_str(&content).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid project JSON: {error}"),
        )
    })?;
    Ok(Some(project))
}

pub async fn get_project(
    State(state): State<AppState>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let project = load_project_file(&state.project_path)
        .await?
        .unwrap_or_default();
    Ok(Json(project))
}

pub async fn save_project(
    State(state): State<AppState>,
    Json(project): Json<Project>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    validate(&project)?;
    let content = serde_json::to_string_pretty(&project).map_err(internal_error)?;
    tokio::fs::write(&state.project_path, content)
        .await
        .map_err(internal_error)?;
    Ok((StatusCode::OK, "Project saved"))
}

fn validate(project: &Project) -> Result<(), (StatusCode, String)> {
    if !(64..=4096).contains(&project.display.width)
        || !(64..=4096).contains(&project.display.height)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Display width and height must each be between 64 and 4096 pixels".into(),
        ));
    }
    if project.screens.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "A project must contain at least one screen".into(),
        ));
    }
    let registry = crate::widgets::WidgetRegistry::builtins();
    for screen in &project.screens {
        for widget in &screen.widgets {
            if let crate::model::WidgetKind::External(package_id) = &widget.kind {
                let packages = crate::widgets::external::load_packages(FsPath::new("widgets"))
                    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
                let package = packages
                    .iter()
                    .find(|p| &p.manifest.id == package_id)
                    .ok_or_else(|| {
                        (
                            StatusCode::BAD_REQUEST,
                            format!("External widget package '{package_id}' is not installed"),
                        )
                    })?;
                crate::widgets::external::validate_instance(package, &widget.custom_properties)
                    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
            } else {
                let plugin = registry
                    .plugin_for(&widget.kind)
                    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
                plugin
                    .validate(widget)
                    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
            }
        }
    }
    Ok(())
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

#[derive(Deserialize)]
pub struct GenerateRequest {
    pub project: Project,
    pub output_dir: String,
}

#[derive(serde::Serialize)]
pub struct GenerateResult {
    pub directory: String,
    pub files: Vec<String>,
}

pub async fn generate_code(
    Json(request): Json<GenerateRequest>,
) -> Result<Json<GenerateResult>, (StatusCode, String)> {
    validate(&request.project)?;

    let output_dir = request.output_dir.trim();
    if output_dir.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Export directory cannot be empty".into(),
        ));
    }

    let directory = PathBuf::from(output_dir);
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(internal_error)?;

    let generated = crate::generator::generate(&request.project)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;

    let c_path = directory.join("tinyui_ui.c");
    let h_path = directory.join("tinyui_ui.h");

    tokio::fs::write(&c_path, generated.c)
        .await
        .map_err(internal_error)?;
    tokio::fs::write(&h_path, generated.h)
        .await
        .map_err(internal_error)?;

    let web_files = crate::web::write_export(&directory, &request.project)
        .await
        .map_err(|error| {
            if error.starts_with("Could not write") || error.starts_with("Could not create") {
                (StatusCode::INTERNAL_SERVER_ERROR, error)
            } else {
                (StatusCode::BAD_REQUEST, error)
            }
        })?;

    let resolved = std::fs::canonicalize(FsPath::new(&directory))
        .unwrap_or(directory)
        .display()
        .to_string();

    let mut files = vec!["tinyui_ui.c".into(), "tinyui_ui.h".into()];
    files.extend(web_files);

    Ok(Json(GenerateResult {
        directory: resolved,
        files,
    }))
}

pub async fn web_preview_page(
    State(state): State<AppState>,
) -> Result<Response, (StatusCode, String)> {
    let project = load_project_file(&state.project_path)
        .await?
        .unwrap_or_default();
    let session = WebSession::new(project).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let html = session
        .render_page(&WebRenderOptions::preview())
        .map_err(internal_error)?;
    *state.web_session.write().await = session;
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response())
}

pub async fn web_preview_css() -> Response {
    crate::web::asset_response(crate::web::WebAsset::Css, None)
}

pub async fn web_preview_js() -> Response {
    crate::web::asset_response(crate::web::WebAsset::Js, None)
}

pub async fn web_preview_htmx() -> Response {
    crate::web::asset_response(crate::web::WebAsset::Htmx, None)
}

pub async fn web_preview_font() -> Response {
    crate::web::asset_response(crate::web::WebAsset::Font, None)
}

pub async fn web_preview_event(
    State(state): State<AppState>,
    request: Request,
) -> Result<Response, ApiError> {
    event_response(&state.web_session, &WebRenderOptions::preview(), request).await
}

pub async fn web_preview_set(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    set_response(
        &state.web_session,
        &WebRenderOptions::preview(),
        &symbol,
        request,
    )
    .await
}

pub async fn web_preview_widget(
    State(state): State<AppState>,
    Path(widget_id): Path<String>,
) -> Result<Response, ApiError> {
    widget_response(&state.web_session, &WebRenderOptions::preview(), &widget_id).await
}

pub async fn web_preview_state(State(state): State<AppState>) -> Result<Response, ApiError> {
    state_response(&state.web_session).await
}

pub async fn web_preview_events(
    State(state): State<AppState>,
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
    events_response(&state.web_session, since).await
}

pub async fn web_preview_screen(
    State(state): State<AppState>,
    request: Request,
) -> Result<Response, ApiError> {
    screen_response(&state.web_session, &WebRenderOptions::preview(), request).await
}

/// Return the built-in widget catalog for future inspector/toolbox integration.
pub async fn get_widgets() -> Json<Vec<crate::widgets::WidgetMetadata>> {
    Json(crate::widgets::WidgetRegistry::builtins().metadata())
}

/// Discover declarative packages from the local `widgets/` directory.
pub async fn get_external_widgets(
) -> Result<Json<Vec<crate::widgets::external::ExternalWidgetPackage>>, (StatusCode, String)> {
    let packages = crate::widgets::external::load_packages(FsPath::new("widgets"))
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(packages))
}

/// Import supported individual widgets from an EEZ Studio LVGL project JSON file.
pub async fn import_eez_lvgl(
    Json(source): Json<serde_json::Value>,
) -> Result<Json<crate::import::ImportResult>, (StatusCode, String)> {
    let result = crate::import::import_eez_lvgl(&source)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(result))
}
