use super::render::{self, normalize_color_arg, RenderState, WebRenderOptions};
use crate::model::{Project, Widget, WidgetKind};
use crate::widgets::external::{load_packages, ExternalWidgetPackage};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const EVENT_LOG_LIMIT: usize = 250;

fn default_webhook_timeout() -> u64 {
    std::env::var("TINYUI_WEBHOOK_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2500)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub url: String,
    #[serde(default = "default_webhook_timeout")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone)]
pub struct EventInput {
    pub widget: String,
    pub event: String,
    pub value: Option<i64>,
    pub checked: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebEventRecord {
    pub revision: u64,
    pub source: String,
    pub event: String,
    pub handler: String,
    pub widget_id: String,
    pub widget_type: String,
    pub value: i64,
    pub checked: bool,
    pub text: String,
    pub screen_id: String,
    pub timestamp_secs: u64,
}

#[derive(Debug, Clone)]
pub struct EventOutcome {
    pub primary_widget_id: String,
    pub changed_widgets: Vec<String>,
    pub revision: u64,
}

#[derive(Debug, Clone)]
pub struct SetterOutcome {
    pub widget_id: String,
    pub revision: u64,
}

#[derive(Debug, Clone)]
struct WidgetInfo {
    id: String,
    widget_type: String,
    screen_id: String,
    kind: WidgetKind,
    text: String,
    value: i32,
    checked: bool,
    min_value: i32,
    max_value: i32,
    handler: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone)]
struct SetterSpec {
    widget_id: String,
    property: SetterProperty,
}

#[derive(Debug, Clone, Copy)]
enum SetterProperty {
    Text,
    TextColor,
    BgColor,
    IconColor,
    Value,
    Checked,
    Visible,
    Enabled,
    Position,
}

#[derive(Debug, Deserialize, Default)]
struct WebhookResponse {
    #[serde(default)]
    updates: Vec<WebhookUpdate>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct WebhookUpdate {
    pub widget: String,
    #[serde(default)]
    pub value: Option<i64>,
    #[serde(default)]
    pub checked: Option<bool>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub bg_color: Option<String>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
}

pub struct WebSession {
    pub project: Project,
    pub active_screen: String,
    pub hidden: HashSet<String>,
    pub disabled: HashSet<String>,
    pub bg_overrides: HashMap<String, String>,
    pub events: Vec<WebEventRecord>,
    pub revision: u64,
    pub webhook: Option<WebhookConfig>,
    external_packages: Vec<ExternalWidgetPackage>,
    setters: HashMap<String, SetterSpec>,
}

impl WebSession {
    pub fn new(project: Project) -> Result<Self, String> {
        if !(64..=4096).contains(&project.display.width)
            || !(64..=4096).contains(&project.display.height)
        {
            return Err("Display width and height must each be between 64 and 4096 pixels".into());
        }
        if project.screens.is_empty() {
            return Err("The project has no screens".into());
        }
        // Reuse the C generator as the parity check so that only projects
        // which can be emitted as LVGL C are accepted for the web target.
        crate::generator::generate(&project)?;
        let needs_externals = project
            .screens
            .iter()
            .flat_map(|screen| screen.widgets.iter())
            .any(|widget| matches!(widget.kind, WidgetKind::External(_)));
        let external_packages = if needs_externals {
            load_packages(Path::new("widgets"))?
        } else {
            Vec::new()
        };
        let active_screen = project.screens[0].id.clone();
        let setters = build_setters(&project);
        Ok(Self {
            project,
            active_screen,
            hidden: HashSet::new(),
            disabled: HashSet::new(),
            bg_overrides: HashMap::new(),
            events: Vec::new(),
            revision: 0,
            webhook: None,
            external_packages,
            setters,
        })
    }

    pub fn set_webhook(&mut self, url: Option<String>) {
        self.webhook = url
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(|url| WebhookConfig {
                url,
                timeout_ms: default_webhook_timeout(),
            });
    }

    pub fn version(&self) -> u64 {
        self.revision
    }

    fn render_state(&self) -> RenderState<'_> {
        RenderState {
            hidden: &self.hidden,
            disabled: &self.disabled,
            bg_overrides: &self.bg_overrides,
            external_packages: &self.external_packages,
            active_screen: &self.active_screen,
            revision: self.revision,
        }
    }

    pub fn render_page(&self, opts: &WebRenderOptions) -> Result<String, String> {
        render::render_page(&self.project, &self.render_state(), opts)
    }

    pub fn render_stage(&self, opts: &WebRenderOptions) -> Result<String, String> {
        render::render_stage(&self.project, &self.render_state(), opts)
    }

    pub fn render_widget_fragment(
        &self,
        widget_id: &str,
        oob: bool,
        opts: &WebRenderOptions,
    ) -> Result<Option<String>, String> {
        let Some(widget) = self.find_widget(widget_id) else {
            return Ok(None);
        };
        render::render_widget_fragment(widget, &self.render_state(), opts, oob).map(Some)
    }

    pub fn set_active_screen(&mut self, screen_id: &str) -> Result<u64, String> {
        if !self
            .project
            .screens
            .iter()
            .any(|screen| screen.id == screen_id)
        {
            return Err(format!("Unknown screen '{screen_id}'"));
        }
        if self.active_screen != screen_id {
            self.active_screen = screen_id.to_string();
            self.revision += 1;
        }
        Ok(self.revision)
    }

    fn find_widget(&self, widget_id: &str) -> Option<&Widget> {
        self.project
            .screens
            .iter()
            .flat_map(|screen| screen.widgets.iter())
            .find(|widget| widget.id == widget_id)
    }

    fn widget_mut(&mut self, widget_id: &str) -> Option<&mut Widget> {
        self.project
            .screens
            .iter_mut()
            .flat_map(|screen| screen.widgets.iter_mut())
            .find(|widget| widget.id == widget_id)
    }

    fn widget_info(&self, widget_id: &str) -> Option<WidgetInfo> {
        for screen in &self.project.screens {
            for widget in &screen.widgets {
                if widget.id == widget_id {
                    return Some(WidgetInfo {
                        id: widget.id.clone(),
                        widget_type: match &widget.kind {
                            WidgetKind::External(package_id) => package_id.clone(),
                            _ => widget.kind.as_str().to_string(),
                        },
                        screen_id: screen.id.clone(),
                        kind: widget.kind.clone(),
                        text: widget.text.clone(),
                        value: widget.value,
                        checked: widget.checked,
                        min_value: widget.min_value,
                        max_value: widget.max_value,
                        handler: widget.event_handler.clone(),
                        x: widget.x,
                        y: widget.y,
                        width: widget.width,
                        height: widget.height,
                    });
                }
            }
        }
        None
    }

    pub async fn submit_event(&mut self, input: EventInput) -> Result<EventOutcome, String> {
        let info = self
            .widget_info(&input.widget)
            .ok_or_else(|| format!("Unknown widget '{}'", input.widget))?;
        if self.disabled.contains(&info.id) {
            return Err(format!("Widget '{}' is disabled", info.id));
        }
        if self.hidden.contains(&info.id) {
            return Err(format!("Widget '{}' is hidden", info.id));
        }
        let event = match input.event.as_str() {
            "click" => "clicked",
            "change" => "value_changed",
            other => other,
        };
        let (new_value, new_checked) = match &info.kind {
            WidgetKind::Button => {
                if event != "clicked" {
                    return Err(format!(
                        "Widget '{}' of type 'button' does not support event '{}'",
                        info.id, event
                    ));
                }
                (info.value, info.checked)
            }
            WidgetKind::Switch => {
                if event != "value_changed" {
                    return Err(format!(
                        "Widget '{}' of type 'switch' does not support event '{}'",
                        info.id, event
                    ));
                }
                let checked = input
                    .checked
                    .or_else(|| input.value.map(|value| value != 0))
                    .ok_or_else(|| {
                        format!(
                            "Event for switch '{}' requires 'checked' or 'value'",
                            info.id
                        )
                    })?;
                (info.value, checked)
            }
            WidgetKind::Slider | WidgetKind::Arc => {
                if event != "value_changed" {
                    return Err(format!(
                        "Widget '{}' of type '{}' does not support event '{}'",
                        info.id, info.widget_type, event
                    ));
                }
                let raw = input
                    .value
                    .or_else(|| {
                        input.checked.map(|checked| {
                            if checked {
                                info.max_value as i64
                            } else {
                                info.min_value as i64
                            }
                        })
                    })
                    .ok_or_else(|| {
                        format!(
                            "Event for widget '{}' requires 'value' or 'checked'",
                            info.id
                        )
                    })?;
                let value = raw.clamp(info.min_value as i64, info.max_value as i64) as i32;
                (value, info.checked)
            }
            _ => {
                return Err(format!(
                    "Widget '{}' of type '{}' does not support display events",
                    info.id, info.widget_type
                ))
            }
        };

        if let Some(widget) = self.widget_mut(&info.id) {
            match info.kind {
                WidgetKind::Switch => widget.checked = new_checked,
                WidgetKind::Slider | WidgetKind::Arc => widget.value = new_value,
                _ => {}
            }
        }

        let timestamp_secs = now_secs();
        let next_revision = self.revision + 1;
        let payload = json!({
            "revision": next_revision,
            "event": event,
            "handler": info.handler,
            "widget_id": info.id,
            "widget_type": info.widget_type,
            "screen_id": info.screen_id,
            "value": new_value,
            "checked": new_checked,
            "text": info.text,
            "x": info.x,
            "y": info.y,
            "width": info.width,
            "height": info.height,
            "timestamp_secs": timestamp_secs,
        });

        let mut changed_widgets = vec![info.id.clone()];
        if let Some(config) = self.webhook.clone() {
            match dispatch_webhook(&config, &payload).await {
                Ok(updates) => {
                    for update in updates {
                        match self.apply_webhook_update(update) {
                            Ok(widget_id) => {
                                if !changed_widgets.contains(&widget_id) {
                                    changed_widgets.push(widget_id);
                                }
                            }
                            Err(error) => eprintln!("TinyUI webhook update rejected: {error}"),
                        }
                    }
                }
                Err(error) => eprintln!("TinyUI webhook error: {error}"),
            }
        }

        self.revision = next_revision;
        let final_info = self
            .widget_info(&info.id)
            .ok_or_else(|| format!("Widget '{}' disappeared", info.id))?;
        self.push_event(WebEventRecord {
            revision: self.revision,
            source: "display".into(),
            event: event.to_string(),
            handler: final_info.handler.clone(),
            widget_id: final_info.id.clone(),
            widget_type: final_info.widget_type.clone(),
            value: i64::from(final_info.value),
            checked: final_info.checked,
            text: final_info.text.clone(),
            screen_id: final_info.screen_id.clone(),
            timestamp_secs: now_secs(),
        });

        Ok(EventOutcome {
            primary_widget_id: info.id,
            changed_widgets,
            revision: self.revision,
        })
    }

    fn apply_webhook_update(&mut self, update: WebhookUpdate) -> Result<String, String> {
        let widget_id = update.widget.trim().to_string();
        if widget_id.is_empty() {
            return Err("Webhook update is missing 'widget'".into());
        }
        let info = self
            .widget_info(&widget_id)
            .ok_or_else(|| format!("Webhook update references unknown widget '{widget_id}'"))?;
        let color = match update.color.as_deref() {
            Some(raw) => Some(normalize_color_arg(raw).ok_or_else(|| {
                format!("Webhook update for '{widget_id}' has invalid color '{raw}'")
            })?),
            None => None,
        };
        let text_color = match update.text_color.as_deref() {
            Some(raw) => Some(normalize_color_arg(raw).ok_or_else(|| {
                format!("Webhook update for '{widget_id}' has invalid text_color '{raw}'")
            })?),
            None => None,
        };
        let bg_color = match update.bg_color.as_deref() {
            Some(raw) => Some(normalize_color_arg(raw).ok_or_else(|| {
                format!("Webhook update for '{widget_id}' has invalid bg_color '{raw}'")
            })?),
            None => None,
        };
        let value = update
            .value
            .map(|raw| raw.clamp(info.min_value as i64, info.max_value as i64) as i32);

        if let Some(widget) = self.widget_mut(&widget_id) {
            if let Some(value) = value {
                widget.value = value;
            }
            if let Some(checked) = update.checked {
                widget.checked = checked;
            } else if matches!(info.kind, WidgetKind::Switch) {
                if let Some(value) = value {
                    widget.checked = value != 0;
                }
            }
            if let Some(text) = update.text {
                widget.text = text;
            }
            if let Some(color) = color {
                widget.color = color;
            }
            if let Some(text_color) = text_color {
                if matches!(info.kind, WidgetKind::Label) {
                    widget.color = text_color;
                } else {
                    widget.text_color = text_color;
                }
            }
            if let Some(x) = update.x {
                widget.x = x;
            }
            if let Some(y) = update.y {
                widget.y = y;
            }
        }
        if let Some(bg_color) = bg_color {
            self.bg_overrides.insert(widget_id.clone(), bg_color);
        }
        if let Some(visible) = update.visible {
            if visible {
                self.hidden.remove(&widget_id);
            } else {
                self.hidden.insert(widget_id.clone());
            }
        }
        if let Some(enabled) = update.enabled {
            if enabled {
                self.disabled.remove(&widget_id);
            } else {
                self.disabled.insert(widget_id.clone());
            }
        }
        Ok(widget_id)
    }

    pub fn apply_setter(
        &mut self,
        symbol: &str,
        args: &HashMap<String, String>,
    ) -> Result<SetterOutcome, String> {
        let spec = self
            .setters
            .get(symbol)
            .cloned()
            .ok_or_else(|| format!("Unknown runtime setter '{symbol}'"))?;
        let info = self
            .widget_info(&spec.widget_id)
            .ok_or_else(|| format!("Widget '{}' disappeared", spec.widget_id))?;
        match spec.property {
            SetterProperty::Text => {
                let text = args
                    .get("text")
                    .or_else(|| args.get("value"))
                    .cloned()
                    .ok_or_else(|| format!("Setter '{symbol}' requires a 'text' argument"))?;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    widget.text = text;
                }
            }
            SetterProperty::TextColor => {
                let color = required_color(args, symbol, &["color_hex", "color", "value"])?;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    if matches!(widget.kind, WidgetKind::Label) {
                        widget.color = color;
                    } else {
                        widget.text_color = color;
                    }
                }
            }
            SetterProperty::BgColor => {
                let color = required_color(args, symbol, &["color_hex", "color", "value"])?;
                self.bg_overrides.insert(spec.widget_id.clone(), color);
            }
            SetterProperty::IconColor => {
                let color = required_color(args, symbol, &["color_hex", "color", "value"])?;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    widget.color = color;
                }
            }
            SetterProperty::Value => {
                let raw = required_arg(args, symbol, &["value"])?;
                let parsed: i64 = raw
                    .trim()
                    .parse()
                    .map_err(|_| format!("Setter '{symbol}' has invalid integer value '{raw}'"))?;
                let value = parsed.clamp(info.min_value as i64, info.max_value as i64) as i32;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    widget.value = value;
                }
            }
            SetterProperty::Checked => {
                let raw = required_arg(args, symbol, &["checked", "value"])?;
                let checked = parse_bool_arg(raw).ok_or_else(|| {
                    format!("Setter '{symbol}' has invalid boolean value '{raw}'")
                })?;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    widget.checked = checked;
                }
            }
            SetterProperty::Visible => {
                let raw = required_arg(args, symbol, &["visible", "value"])?;
                let visible = parse_bool_arg(raw).ok_or_else(|| {
                    format!("Setter '{symbol}' has invalid boolean value '{raw}'")
                })?;
                if visible {
                    self.hidden.remove(&spec.widget_id);
                } else {
                    self.hidden.insert(spec.widget_id.clone());
                }
            }
            SetterProperty::Enabled => {
                let raw = required_arg(args, symbol, &["enabled", "value"])?;
                let enabled = parse_bool_arg(raw).ok_or_else(|| {
                    format!("Setter '{symbol}' has invalid boolean value '{raw}'")
                })?;
                if enabled {
                    self.disabled.remove(&spec.widget_id);
                } else {
                    self.disabled.insert(spec.widget_id.clone());
                }
            }
            SetterProperty::Position => {
                let raw_x = required_arg(args, symbol, &["x"])?;
                let raw_y = required_arg(args, symbol, &["y"])?;
                let x: i32 = raw_x
                    .trim()
                    .parse()
                    .map_err(|_| format!("Setter '{symbol}' has invalid x value '{raw_x}'"))?;
                let y: i32 = raw_y
                    .trim()
                    .parse()
                    .map_err(|_| format!("Setter '{symbol}' has invalid y value '{raw_y}'"))?;
                if let Some(widget) = self.widget_mut(&spec.widget_id) {
                    widget.x = x;
                    widget.y = y;
                }
            }
        }

        self.revision += 1;
        let final_info = self
            .widget_info(&spec.widget_id)
            .ok_or_else(|| format!("Widget '{}' disappeared", spec.widget_id))?;
        self.push_event(WebEventRecord {
            revision: self.revision,
            source: "setter".into(),
            event: "setter".into(),
            handler: symbol.to_string(),
            widget_id: final_info.id,
            widget_type: final_info.widget_type,
            value: i64::from(final_info.value),
            checked: final_info.checked,
            text: final_info.text,
            screen_id: final_info.screen_id,
            timestamp_secs: now_secs(),
        });
        Ok(SetterOutcome {
            widget_id: spec.widget_id,
            revision: self.revision,
        })
    }

    fn push_event(&mut self, record: WebEventRecord) {
        if self.events.len() >= EVENT_LOG_LIMIT {
            let overflow = self.events.len() - (EVENT_LOG_LIMIT - 1);
            self.events.drain(0..overflow);
        }
        self.events.push(record);
    }

    pub fn snapshot_json(&self) -> Value {
        let overrides: BTreeMap<_, _> = self
            .bg_overrides
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        json!({
            "revision": self.revision,
            "active_screen": self.active_screen,
            "project": self.project,
            "hidden": sorted_set(&self.hidden),
            "disabled": sorted_set(&self.disabled),
            "bg_overrides": overrides,
            "events": self.events,
        })
    }

    pub fn events_json(&self, since: Option<u64>) -> Value {
        let events: Vec<_> = self
            .events
            .iter()
            .filter(|event| since.is_none_or(|since| event.revision > since))
            .cloned()
            .collect();
        json!({
            "revision": self.revision,
            "events": events,
        })
    }
}

fn build_setters(project: &Project) -> HashMap<String, SetterSpec> {
    let mut setters = HashMap::new();
    for screen in &project.screens {
        for widget in &screen.widgets {
            let ident = crate::generator::c_identifier(&widget.id, "widget");
            let base = format!("tinyui_set_{ident}_");
            let mut insert = |name: &str, property: SetterProperty| {
                setters.insert(
                    format!("{base}{name}"),
                    SetterSpec {
                        widget_id: widget.id.clone(),
                        property,
                    },
                );
            };
            match &widget.kind {
                WidgetKind::Label | WidgetKind::Button => {
                    insert("text", SetterProperty::Text);
                    insert("text_color", SetterProperty::TextColor);
                }
                WidgetKind::Icon => {
                    insert("icon_color", SetterProperty::IconColor);
                }
                WidgetKind::Switch => {
                    insert("checked", SetterProperty::Checked);
                }
                WidgetKind::Slider | WidgetKind::Bar | WidgetKind::Arc => {
                    insert("value", SetterProperty::Value);
                }
                WidgetKind::External(_) | WidgetKind::Container => {}
            }
            insert("bg_color", SetterProperty::BgColor);
            insert("visible", SetterProperty::Visible);
            insert("position", SetterProperty::Position);
            insert("enabled", SetterProperty::Enabled);
        }
    }
    setters
}

fn required_arg<'a>(
    args: &'a HashMap<String, String>,
    symbol: &str,
    keys: &[&str],
) -> Result<&'a str, String> {
    keys.iter()
        .find_map(|key| args.get(*key).map(String::as_str))
        .ok_or_else(|| format!("Setter '{symbol}' requires one of: {}", keys.join(", ")))
}

fn required_color(
    args: &HashMap<String, String>,
    symbol: &str,
    keys: &[&str],
) -> Result<String, String> {
    let raw = required_arg(args, symbol, keys)?;
    normalize_color_arg(raw)
        .ok_or_else(|| format!("Setter '{symbol}' has invalid color value '{raw}'"))
}

fn parse_bool_arg(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn sorted_set(set: &HashSet<String>) -> Vec<String> {
    let mut values: Vec<_> = set.iter().cloned().collect();
    values.sort();
    values
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

async fn dispatch_webhook(
    config: &WebhookConfig,
    payload: &Value,
) -> Result<Vec<WebhookUpdate>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(config.timeout_ms.max(100)))
        .build()
        .map_err(|error| format!("Could not build webhook HTTP client: {error}"))?;
    let response = client
        .post(&config.url)
        .header("X-TinyUI-Webhook", "display-event")
        .json(payload)
        .send()
        .await
        .map_err(|error| format!("Webhook request failed: {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("Could not read webhook response: {error}"))?;
    if !status.is_success() {
        let preview: String = body.chars().take(200).collect();
        return Err(format!("Webhook returned {status}: {preview}"));
    }
    parse_webhook_response(&body)
}

fn parse_webhook_response(body: &str) -> Result<Vec<WebhookUpdate>, String> {
    if body.trim().is_empty() {
        return Ok(Vec::new());
    }
    let parsed: WebhookResponse = serde_json::from_str(body)
        .map_err(|error| format!("Webhook response is not valid JSON: {error}"))?;
    Ok(parsed.updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Screen;
    use crate::widgets::WidgetRegistry;
    use axum::{extract::State, routing::post, Json, Router};
    use std::sync::Arc;

    fn project_with_controls() -> Project {
        let mut project = Project::default();
        let registry = WidgetRegistry::builtins();
        let mut switch = registry.default_widget("switch", "wifi").unwrap();
        switch.checked = false;
        let mut slider = registry.default_widget("slider", "brightness").unwrap();
        slider.min_value = -10;
        slider.max_value = 90;
        slider.value = 20;
        let mut bar = registry.default_widget("bar", "battery").unwrap();
        bar.value = 80;
        let mut arc = registry.default_widget("arc", "dial").unwrap();
        arc.min_value = 0;
        arc.max_value = 200;
        arc.value = 100;
        let icon = registry.default_widget("icon", "wifi_icon").unwrap();
        project.screens[0]
            .widgets
            .extend([switch, slider, bar, arc, icon]);
        project
    }

    fn args(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[tokio::test]
    async fn submits_button_click_and_records_event_snapshot() {
        let mut project = Project::default();
        project.screens[0].widgets[1].event_handler = "ui_event_pressed".into();
        let mut session = WebSession::new(project).unwrap();
        let outcome = session
            .submit_event(EventInput {
                widget: "button_1".into(),
                event: "click".into(),
                value: None,
                checked: None,
            })
            .await
            .unwrap();
        assert_eq!(outcome.primary_widget_id, "button_1");
        assert_eq!(outcome.changed_widgets, vec!["button_1"]);
        assert_eq!(outcome.revision, 1);
        assert_eq!(session.events.len(), 1);
        assert_eq!(session.events[0].event, "clicked");
        assert_eq!(session.events[0].handler, "ui_event_pressed");
        assert_eq!(session.events[0].source, "display");
        assert_eq!(session.events[0].value, 50);

        let snapshot = session.snapshot_json();
        assert_eq!(snapshot["revision"], 1);
        assert_eq!(snapshot["active_screen"], "main");
        assert_eq!(snapshot["project"]["name"], "Hello Display");

        let events = session.events_json(Some(0));
        assert_eq!(events["events"].as_array().unwrap().len(), 1);
        let stale = session.events_json(Some(1));
        assert_eq!(stale["events"].as_array().unwrap().len(), 0);

        let wrong = session
            .submit_event(EventInput {
                widget: "button_1".into(),
                event: "value_changed".into(),
                value: Some(1),
                checked: None,
            })
            .await;
        assert!(wrong.unwrap_err().contains("does not support event"));
        let unknown = session
            .submit_event(EventInput {
                widget: "missing".into(),
                event: "clicked".into(),
                value: None,
                checked: None,
            })
            .await;
        assert!(unknown.unwrap_err().contains("Unknown widget"));

        session.disabled.insert("button_1".into());
        let disabled = session
            .submit_event(EventInput {
                widget: "button_1".into(),
                event: "clicked".into(),
                value: None,
                checked: None,
            })
            .await;
        assert!(disabled.unwrap_err().contains("disabled"));
        assert_eq!(session.revision, 1);
    }

    #[tokio::test]
    async fn handles_switch_slider_and_arc_value_changes_with_clamping() {
        let mut session = WebSession::new(project_with_controls()).unwrap();

        let switching = session
            .submit_event(EventInput {
                widget: "wifi".into(),
                event: "value_changed".into(),
                value: None,
                checked: Some(true),
            })
            .await
            .unwrap();
        assert!(session.find_widget("wifi").unwrap().checked);
        assert_eq!(switching.revision, 1);
        session
            .submit_event(EventInput {
                widget: "wifi".into(),
                event: "change".into(),
                value: Some(0),
                checked: None,
            })
            .await
            .unwrap();
        assert!(!session.find_widget("wifi").unwrap().checked);

        let missing = session
            .submit_event(EventInput {
                widget: "wifi".into(),
                event: "value_changed".into(),
                value: None,
                checked: None,
            })
            .await;
        assert!(missing.unwrap_err().contains("requires 'checked'"));

        session
            .submit_event(EventInput {
                widget: "brightness".into(),
                event: "value_changed".into(),
                value: Some(500),
                checked: None,
            })
            .await
            .unwrap();
        assert_eq!(session.find_widget("brightness").unwrap().value, 90);

        session
            .submit_event(EventInput {
                widget: "dial".into(),
                event: "change".into(),
                value: Some(-5),
                checked: None,
            })
            .await
            .unwrap();
        assert_eq!(session.find_widget("dial").unwrap().value, 0);
        let events = session.events_json(Some(2));
        let records = events["events"].as_array().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["value"], 90);
        assert_eq!(records[1]["event"], "value_changed");

        let unsupported = session
            .submit_event(EventInput {
                widget: "battery".into(),
                event: "value_changed".into(),
                value: Some(10),
                checked: None,
            })
            .await;
        assert!(unsupported
            .unwrap_err()
            .contains("does not support display events"));
    }

    #[test]
    fn build_setters_matches_every_generated_runtime_setter() {
        let project = project_with_controls();
        let generated = crate::generator::generate(&project).unwrap();
        let setters = build_setters(&project);
        for line in generated.h.lines() {
            if let Some(declaration) = line.strip_prefix("void tinyui_set_") {
                let symbol = format!("tinyui_set_{}", declaration.split('(').next().unwrap());
                assert!(
                    setters.contains_key(&symbol),
                    "web session is missing runtime setter {symbol}"
                );
            }
        }
        for symbol in setters.keys() {
            assert!(
                generated.h.contains(&format!("void {symbol}(")),
                "generated header is missing web setter {symbol}"
            );
        }
    }

    #[test]
    fn applies_runtime_setters_for_all_widget_properties() {
        let mut session = WebSession::new(project_with_controls()).unwrap();
        let mut revision = 0;

        let outcome = session
            .apply_setter("tinyui_set_label_1_text", &args(&[("text", "Updated")]))
            .unwrap();
        revision += 1;
        assert_eq!(outcome.revision, revision);
        assert_eq!(session.find_widget("label_1").unwrap().text, "Updated");

        session
            .apply_setter(
                "tinyui_set_label_1_text_color",
                &args(&[("color_hex", "0x112233")]),
            )
            .unwrap();
        let label = session.find_widget("label_1").unwrap();
        assert_eq!(label.color, "#112233");
        assert_eq!(label.text_color, "#ffffff");

        session
            .apply_setter(
                "tinyui_set_button_1_text_color",
                &args(&[("color", "#AABBCC")]),
            )
            .unwrap();
        assert_eq!(
            session.find_widget("button_1").unwrap().text_color,
            "#aabbcc"
        );
        session
            .apply_setter("tinyui_set_button_1_text", &args(&[("value", "Run")]))
            .unwrap();
        assert_eq!(session.find_widget("button_1").unwrap().text, "Run");
        session
            .apply_setter(
                "tinyui_set_wifi_icon_icon_color",
                &args(&[("value", "4276803")]),
            )
            .unwrap();
        assert_eq!(session.find_widget("wifi_icon").unwrap().color, "#414243");

        session
            .apply_setter("tinyui_set_wifi_checked", &args(&[("checked", "on")]))
            .unwrap();
        assert!(session.find_widget("wifi").unwrap().checked);
        session
            .apply_setter("tinyui_set_wifi_checked", &args(&[("value", "0")]))
            .unwrap();
        assert!(!session.find_widget("wifi").unwrap().checked);

        session
            .apply_setter("tinyui_set_brightness_value", &args(&[("value", "999")]))
            .unwrap();
        assert_eq!(session.find_widget("brightness").unwrap().value, 90);
        session
            .apply_setter("tinyui_set_battery_value", &args(&[("value", "5")]))
            .unwrap();
        assert_eq!(session.find_widget("battery").unwrap().value, 5);
        session
            .apply_setter("tinyui_set_dial_value", &args(&[("value", "-1")]))
            .unwrap();
        assert_eq!(session.find_widget("dial").unwrap().value, 0);

        session
            .apply_setter(
                "tinyui_set_label_1_bg_color",
                &args(&[("color", "#010203")]),
            )
            .unwrap();
        assert_eq!(session.bg_overrides.get("label_1").unwrap(), "#010203");
        session
            .apply_setter("tinyui_set_label_1_visible", &args(&[("visible", "false")]))
            .unwrap();
        assert!(session.hidden.contains("label_1"));
        session
            .apply_setter("tinyui_set_label_1_visible", &args(&[("visible", "1")]))
            .unwrap();
        assert!(!session.hidden.contains("label_1"));
        session
            .apply_setter("tinyui_set_label_1_enabled", &args(&[("enabled", "off")]))
            .unwrap();
        assert!(session.disabled.contains("label_1"));
        session
            .apply_setter("tinyui_set_label_1_enabled", &args(&[("enabled", "yes")]))
            .unwrap();
        assert!(!session.disabled.contains("label_1"));
        session
            .apply_setter(
                "tinyui_set_label_1_position",
                &args(&[("x", "-5"), ("y", "17")]),
            )
            .unwrap();
        let label = session.find_widget("label_1").unwrap();
        assert_eq!((label.x, label.y), (-5, 17));

        assert!(session
            .apply_setter("tinyui_set_missing_text", &args(&[("text", "x")]))
            .unwrap_err()
            .contains("Unknown runtime setter"));
        assert!(session
            .apply_setter("tinyui_set_label_1_text", &HashMap::new())
            .unwrap_err()
            .contains("requires a 'text' argument"));
        assert!(session
            .apply_setter(
                "tinyui_set_label_1_bg_color",
                &args(&[("color", "not-a-color")]),
            )
            .unwrap_err()
            .contains("invalid color"));
        assert!(session
            .apply_setter("tinyui_set_brightness_value", &args(&[("value", "abc")]))
            .unwrap_err()
            .contains("invalid integer"));
        assert!(session
            .apply_setter("tinyui_set_wifi_checked", &args(&[("checked", "maybe")]))
            .unwrap_err()
            .contains("invalid boolean"));
        assert!(session
            .apply_setter(
                "tinyui_set_label_1_position",
                &args(&[("x", "1"), ("y", "bad")]),
            )
            .unwrap_err()
            .contains("invalid y"));
        assert!(revision < session.revision);
    }

    #[test]
    fn applies_webhook_updates_to_primary_and_secondary_widgets() {
        let mut session = WebSession::new(project_with_controls()).unwrap();
        let updated = session
            .apply_webhook_update(WebhookUpdate {
                widget: "label_1".into(),
                text: Some("Hooked".into()),
                color: Some("#AABBCC".into()),
                bg_color: Some("#010203".into()),
                visible: Some(false),
                enabled: Some(false),
                x: Some(12),
                y: Some(34),
                ..WebhookUpdate::default()
            })
            .unwrap();
        assert_eq!(updated, "label_1");
        let label = session.find_widget("label_1").unwrap();
        assert_eq!(label.text, "Hooked");
        assert_eq!(label.color, "#aabbcc");
        assert_eq!((label.x, label.y), (12, 34));
        assert_eq!(session.bg_overrides.get("label_1").unwrap(), "#010203");
        assert!(session.hidden.contains("label_1"));
        assert!(session.disabled.contains("label_1"));

        session
            .apply_webhook_update(WebhookUpdate {
                widget: "button_1".into(),
                text_color: Some("#ff0000".into()),
                checked: Some(true),
                visible: Some(true),
                enabled: Some(true),
                ..WebhookUpdate::default()
            })
            .unwrap();
        assert_eq!(
            session.find_widget("button_1").unwrap().text_color,
            "#ff0000"
        );
        assert!(!session.hidden.contains("button_1"));
        assert!(!session.disabled.contains("button_1"));

        session
            .apply_webhook_update(WebhookUpdate {
                widget: "label_1".into(),
                text_color: Some("#00ff00".into()),
                ..WebhookUpdate::default()
            })
            .unwrap();
        assert_eq!(session.find_widget("label_1").unwrap().color, "#00ff00");

        session.find_widget_mut_for_test("wifi").checked = true;
        session
            .apply_webhook_update(WebhookUpdate {
                widget: "wifi".into(),
                value: Some(0),
                ..WebhookUpdate::default()
            })
            .unwrap();
        assert!(!session.find_widget("wifi").unwrap().checked);

        assert!(session
            .apply_webhook_update(WebhookUpdate {
                widget: "missing".into(),
                ..WebhookUpdate::default()
            })
            .unwrap_err()
            .contains("unknown widget"));
        assert!(session
            .apply_webhook_update(WebhookUpdate {
                widget: "label_1".into(),
                color: Some("bad".into()),
                ..WebhookUpdate::default()
            })
            .unwrap_err()
            .contains("invalid color"));
    }

    impl WebSession {
        fn find_widget_mut_for_test(&mut self, widget_id: &str) -> &mut Widget {
            self.widget_mut(widget_id).unwrap()
        }
    }

    #[test]
    fn parses_webhook_responses() {
        assert!(parse_webhook_response("   ").unwrap().is_empty());
        assert!(parse_webhook_response("{}").unwrap().is_empty());
        let updates = parse_webhook_response(
            r#"{"updates":[{"widget":"label_1","text":"Updated","value":42}]}"#,
        )
        .unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].widget, "label_1");
        assert_eq!(updates[0].text.as_deref(), Some("Updated"));
        assert_eq!(updates[0].value, Some(42));
        assert!(parse_webhook_response("not json")
            .unwrap_err()
            .contains("not valid JSON"));
    }

    async fn mock_webhook(
        State(received): State<Arc<tokio::sync::Mutex<Option<Value>>>>,
        Json(payload): Json<Value>,
    ) -> Json<Value> {
        *received.lock().await = Some(payload);
        Json(json!({
            "updates": [
                {"widget": "label_1", "text": "From cloud", "bg_color": "#101112"}
            ]
        }))
    }

    #[tokio::test]
    async fn forwards_display_events_to_webhook_and_applies_updates() {
        let received = Arc::new(tokio::sync::Mutex::new(None));
        let app = Router::new()
            .route("/hook", post(mock_webhook))
            .with_state(received.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let mut project = Project::default();
        project.screens[0].widgets[1].event_handler = "ui_event_go".into();
        let mut session = WebSession::new(project).unwrap();
        session.webhook = Some(WebhookConfig {
            url: format!("http://{address}/hook"),
            timeout_ms: 2000,
        });
        let outcome = session
            .submit_event(EventInput {
                widget: "button_1".into(),
                event: "clicked".into(),
                value: None,
                checked: None,
            })
            .await
            .unwrap();
        server.abort();

        assert_eq!(outcome.revision, 1);
        assert_eq!(outcome.changed_widgets, vec!["button_1", "label_1"]);
        assert_eq!(session.find_widget("label_1").unwrap().text, "From cloud");
        assert_eq!(session.bg_overrides.get("label_1").unwrap(), "#101112");
        assert_eq!(session.events.len(), 1);
        let payload = received
            .lock()
            .await
            .clone()
            .expect("webhook received event");
        assert_eq!(payload["widget_id"], "button_1");
        assert_eq!(payload["event"], "clicked");
        assert_eq!(payload["handler"], "ui_event_go");
        assert_eq!(payload["revision"], 1);
    }

    #[test]
    fn switches_active_screen_and_validates_screen_ids() {
        let mut project = Project::default();
        project.screens.push(Screen {
            id: "settings".into(),
            name: "Settings".into(),
            widgets: Vec::new(),
        });
        let mut session = WebSession::new(project).unwrap();
        assert_eq!(session.set_active_screen("main").unwrap(), 0);
        assert_eq!(session.set_active_screen("settings").unwrap(), 1);
        assert_eq!(session.active_screen, "settings");
        assert!(session
            .set_active_screen("missing")
            .unwrap_err()
            .contains("Unknown screen"));
    }
}
