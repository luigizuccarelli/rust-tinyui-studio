mod generator;
mod import;
mod model;
mod routes;
mod web;
mod widgets;

use axum::{
    routing::{get, post},
    Router,
};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};
use tokio::sync::RwLock;
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("rust-tinyui-studio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.first().map(String::as_str) == Some("--web") {
        if let Err(error) = run_web_mode(&args[1..]).await {
            eprintln!("TinyUI web error: {error}");
            std::process::exit(1);
        }
        return;
    }
    if !args.is_empty() {
        eprintln!("Unknown argument: {}", args[0]);
        eprintln!();
        print_help();
        std::process::exit(2);
    }
    if let Err(error) = run_editor().await {
        eprintln!("TinyUI Studio error: {error}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "TinyUI Studio {}

Usage:
  cargo run                                  Start the visual editor on 0.0.0.0:3000
  cargo run -- --web [options]               Serve the HTML/JavaScript/hmtx web target

Web target options:
  --project <file>     Project JSON to render (default: projects/hello-display.json)
  --dir <directory>    Exported output directory containing tinyui_web_state.json
  --host <address>     Bind address (default: 0.0.0.0)
  --port <port>        Bind port (default: 8080)
  --webhook <url>      Forward display events as JSON to a cloud endpoint
  --help, -h           Show this help
  --version, -V        Show the version",
        env!("CARGO_PKG_VERSION")
    );
}

async fn run_editor() -> Result<(), String> {
    let project_path = PathBuf::from("projects/hello-display.json");
    if let Some(parent) = project_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create projects directory: {error}"))?;
    }

    let initial_session = web::WebSession::new(model::Project::default())
        .map_err(|error| format!("Could not initialize web preview session: {error}"))?;
    let state = routes::AppState {
        project_path,
        web_session: Arc::new(RwLock::new(initial_session)),
    };

    let app = Router::new()
        .route("/", get(routes::index))
        .route(
            "/api/project",
            get(routes::get_project).put(routes::save_project),
        )
        .route("/api/generate", post(routes::generate_code))
        .route("/api/widgets", get(routes::get_widgets))
        .route("/api/external-widgets", get(routes::get_external_widgets))
        .route("/api/import/eez-lvgl", post(routes::import_eez_lvgl))
        .route("/web", get(routes::web_preview_page))
        .route("/web/tinyui_web.css", get(routes::web_preview_css))
        .route("/web/tinyui_web.js", get(routes::web_preview_js))
        .route("/web/htmx.min.js", get(routes::web_preview_htmx))
        .route(
            "/web/tinyui_fontawesome.woff2",
            get(routes::web_preview_font),
        )
        .route("/web/api/tinyui/event", post(routes::web_preview_event))
        .route(
            "/web/api/tinyui/set/{symbol}",
            post(routes::web_preview_set),
        )
        .route(
            "/web/api/tinyui/widgets/{widget_id}",
            get(routes::web_preview_widget),
        )
        .route("/web/api/tinyui/state", get(routes::web_preview_state))
        .route("/web/api/tinyui/events", get(routes::web_preview_events))
        .route("/web/api/tinyui/screen", post(routes::web_preview_screen))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    let address = SocketAddr::from(([0, 0, 0, 0], 3000));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| format!("Could not bind editor server on {address}: {error}"))?;

    println!(
        "TinyUI Studio v{}: http://{address}",
        env!("CARGO_PKG_VERSION")
    );
    axum::serve(listener, app)
        .await
        .map_err(|error| format!("Editor server error: {error}"))
}

struct WebModeOptions {
    project: Option<PathBuf>,
    dir: Option<PathBuf>,
    host: String,
    port: u16,
    webhook: Option<String>,
}

fn option_value(
    args: &[String],
    index: &mut usize,
    inline: Option<&str>,
    flag: &str,
) -> Result<String, String> {
    if let Some(value) = inline {
        return Ok(value.to_string());
    }
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("Missing value for {flag}"))
}

fn parse_web_options(args: &[String]) -> Result<WebModeOptions, String> {
    let mut options = WebModeOptions {
        project: None,
        dir: None,
        host: "0.0.0.0".into(),
        port: 8080,
        webhook: None,
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag, Some(value)),
            None => (arg.as_str(), None),
        };
        match flag {
            "--project" => {
                options.project = Some(PathBuf::from(option_value(args, &mut index, inline, flag)?))
            }
            "--dir" => {
                options.dir = Some(PathBuf::from(option_value(args, &mut index, inline, flag)?))
            }
            "--host" => options.host = option_value(args, &mut index, inline, flag)?,
            "--port" => {
                let raw = option_value(args, &mut index, inline, flag)?;
                options.port = raw
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port '{raw}'"))?;
            }
            "--webhook" => options.webhook = Some(option_value(args, &mut index, inline, flag)?),
            other => return Err(format!("Unknown option '{other}'")),
        }
        index += 1;
    }
    if options.project.is_some() && options.dir.is_some() {
        return Err("Use either --project or --dir, not both".into());
    }
    Ok(options)
}

async fn run_web_mode(args: &[String]) -> Result<(), String> {
    let options = parse_web_options(args)?;
    let (project, asset_dir) = if let Some(directory) = &options.dir {
        let state_path = directory.join("tinyui_web_state.json");
        let content = tokio::fs::read_to_string(&state_path)
            .await
            .map_err(|error| {
                format!(
                    "Could not read {}: {error}. Generate the web target from TinyUI Studio first.",
                    state_path.display()
                )
            })?;
        let project: model::Project = serde_json::from_str(&content).map_err(|error| {
            format!("Invalid project JSON in {}: {error}", state_path.display())
        })?;
        (project, Some(directory.clone()))
    } else {
        let project_path = options
            .project
            .clone()
            .unwrap_or_else(|| PathBuf::from("projects/hello-display.json"));
        if project_path.exists() {
            let content = tokio::fs::read_to_string(&project_path)
                .await
                .map_err(|error| format!("Could not read {}: {error}", project_path.display()))?;
            let project: model::Project = serde_json::from_str(&content).map_err(|error| {
                format!(
                    "Invalid project JSON in {}: {error}",
                    project_path.display()
                )
            })?;
            (project, None)
        } else if options.project.is_some() {
            return Err(format!(
                "Project file not found: {}",
                project_path.display()
            ));
        } else {
            (model::Project::default(), None)
        }
    };

    let mut session = web::WebSession::new(project)?;
    session.set_webhook(options.webhook.clone());
    let shared = Arc::new(RwLock::new(session));
    web::serve(
        shared,
        web::WebRenderOptions::exported(),
        asset_dir,
        &options.host,
        options.port,
    )
    .await
}
