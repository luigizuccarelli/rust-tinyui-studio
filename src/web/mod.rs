mod render;
mod server;
mod session;

pub use render::WebRenderOptions;
pub use server::{
    asset_response, event_response, events_response, screen_response, serve, set_response,
    state_response, widget_response, ApiError, WebAsset,
};
pub use session::WebSession;

use crate::model::Project;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;

pub type SharedSession = Arc<RwLock<WebSession>>;

pub struct WebExport {
    pub html: String,
    pub css: &'static str,
    pub js: &'static str,
    pub htmx: &'static str,
    pub font: &'static [u8],
    pub state_json: String,
}

pub fn generate_export(project: &Project) -> Result<WebExport, String> {
    let session = WebSession::new(project.clone())?;
    let html = session.render_page(&WebRenderOptions::exported())?;
    let state_json = serde_json::to_string_pretty(project)
        .map_err(|error| format!("Could not serialize web state: {error}"))?;
    Ok(WebExport {
        html,
        css: render::WEB_CSS,
        js: render::WEB_JS,
        htmx: render::HTMX_JS,
        font: render::FONTAWESOME_WOFF2,
        state_json,
    })
}

pub async fn write_export(directory: &Path, project: &Project) -> Result<Vec<String>, String> {
    let export = generate_export(project)?;
    tokio::fs::create_dir_all(directory)
        .await
        .map_err(|error| format!("Could not create {}: {error}", directory.display()))?;
    let files: [(&str, &[u8]); 6] = [
        ("tinyui_ui.html", export.html.as_bytes()),
        ("tinyui_web.css", export.css.as_bytes()),
        ("tinyui_web.js", export.js.as_bytes()),
        ("htmx.min.js", export.htmx.as_bytes()),
        ("tinyui_fontawesome.woff2", export.font),
        ("tinyui_web_state.json", export.state_json.as_bytes()),
    ];
    let mut written = Vec::new();
    for (name, bytes) in files {
        let path = directory.join(name);
        tokio::fs::write(&path, bytes)
            .await
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        written.push(name.to_string());
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn generate_export_contains_self_contained_bundle_and_state() {
        let project = Project::default();
        let export = generate_export(&project).unwrap();
        assert!(export.html.contains("href=\"./tinyui_web.css\""));
        assert!(export.html.contains("src=\"./htmx.min.js\""));
        assert!(export.html.contains("src=\"./tinyui_web.js\""));
        assert!(export.html.contains("data-tinyui-api=\"/api/tinyui\""));
        assert!(export.css.contains("@font-face"));
        assert!(export.css.contains("url(\"./tinyui_fontawesome.woff2\")"));
        assert!(export.js.contains("tinyui:event"));
        assert!(export.htmx.contains("htmx"));
        assert!(!export.font.is_empty());
        let state: Project = serde_json::from_str(&export.state_json).unwrap();
        assert_eq!(state.name, "Hello Display");
        assert_eq!(state.screens[0].widgets.len(), 2);
    }

    #[tokio::test]
    async fn write_export_writes_all_six_bundle_files() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "tinyui-web-export-test-{}-{stamp}",
            std::process::id()
        ));
        let project = Project::default();
        let written = write_export(&directory, &project).await.unwrap();
        assert_eq!(
            written,
            vec![
                "tinyui_ui.html",
                "tinyui_web.css",
                "tinyui_web.js",
                "htmx.min.js",
                "tinyui_fontawesome.woff2",
                "tinyui_web_state.json"
            ]
        );
        for name in &written {
            let metadata = tokio::fs::metadata(directory.join(name)).await.unwrap();
            assert!(metadata.len() > 0, "{name} should not be empty");
        }
        let html = tokio::fs::read_to_string(directory.join("tinyui_ui.html"))
            .await
            .unwrap();
        assert!(html.contains("id=\"tinyui-widget-button_1\""));
        let state = tokio::fs::read_to_string(directory.join("tinyui_web_state.json"))
            .await
            .unwrap();
        let parsed: Project = serde_json::from_str(&state).unwrap();
        assert_eq!(parsed.name, project.name);
        tokio::fs::remove_dir_all(&directory).await.unwrap();
    }
}
