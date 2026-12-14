mod generator;
mod import;
mod model;
mod routes;
mod widgets;

use axum::{
    routing::{get, post},
    Router,
};
use std::{net::SocketAddr, path::PathBuf};
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let project_path = PathBuf::from("projects/hello-display.json");
    if let Some(parent) = project_path.parent() {
        std::fs::create_dir_all(parent).expect("create projects directory");
    }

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
        .nest_service("/static", ServeDir::new("static"))
        .with_state(project_path);

    let address = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("bind local server");

    println!("TinyUI Studio v0.20.0: http://{address}");
    axum::serve(listener, app).await.expect("server error");
}
