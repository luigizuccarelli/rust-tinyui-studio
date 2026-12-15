//! Best-effort importer for individual widgets in EEZ Studio LVGL projects.
//! It reads the JSON project tree but never imports EEZ Flow or generated code.
use crate::model::Widget;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub widgets: Vec<Widget>,
    pub imported: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

fn number(node: &Value, key: &str, fallback: i64) -> i64 {
    node.get(key).and_then(Value::as_i64).unwrap_or(fallback)
}
fn text(node: &Value, key: &str, fallback: &str) -> String {
    node.get(key)
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_string()
}
fn safe_id(value: &str) -> String {
    let clean: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim_matches('_');
    if clean.is_empty() {
        "widget".into()
    } else {
        clean.chars().take(48).collect()
    }
}

fn map_widget(
    node: &Value,
    offset_x: i64,
    offset_y: i64,
    warnings: &mut Vec<String>,
) -> Option<Widget> {
    let source_type = node.get("type").and_then(Value::as_str)?;
    let kind = match source_type {
        "LVGLLabelWidget" => "label",
        "LVGLButtonWidget" => "button",
        "LVGLSliderWidget" => "slider",
        "LVGLSwitchWidget" => "switch",
        "LVGLBarWidget" => "bar",
        "LVGLArcWidget" => "arc",
        _ => return None,
    };
    let source_id = text(node, "objID", source_type);
    let id = format!("eez_{}_{}", kind.replace('-', "_"), safe_id(&source_id));
    let registry = crate::widgets::WidgetRegistry::builtins();
    let mut widget = registry.default_widget(kind, &id).ok()?;

    widget.x = (number(node, "left", 20) + offset_x).clamp(0, 10000) as i32;
    widget.y = (number(node, "top", 20) + offset_y).clamp(0, 10000) as i32;
    widget.width = number(node, "width", 100).clamp(12, 4096) as u32;
    widget.height = number(node, "height", 32).clamp(12, 4096) as u32;
    match kind {
        "label" => {
            widget.text = text(node, "text", "Imported label");
            if text(node, "textType", "literal") != "literal" {
                warnings.push(format!(
                    "{}: dynamic label text was replaced with its static fallback.",
                    id
                ));
            }
        }
        "button" => widget.text = "Button".into(),
        "slider" | "bar" | "arc" => {
            widget.min_value =
                number(node, "rangeMin", 0).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            widget.max_value =
                number(node, "rangeMax", 100).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            widget.value = number(node, "value", 0).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            if widget.max_value <= widget.min_value {
                widget.max_value = widget.min_value.saturating_add(100);
                warnings.push(format!(
                    "{}: invalid source range replaced with a 100-point range.",
                    id
                ));
            }
            widget.value = widget.value.clamp(widget.min_value, widget.max_value);
        }
        "switch" => {
            widget.checked = node
                .get("checkedState")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        }
        _ => {}
    }
    let named_style = node
        .pointer("/style/useStyle")
        .and_then(Value::as_str)
        .map(|name| name != "default")
        .unwrap_or(false);
    let has_local_style_data = node
        .get("localStyles")
        .and_then(Value::as_object)
        .map(|styles| styles.keys().any(|key| key != "objID"))
        .unwrap_or(false);
    if named_style || has_local_style_data {
        warnings.push(format!(
            "{}: EEZ styles were not fully translated; TinyUI defaults were used for appearance.",
            id
        ));
    }
    if node
        .get("eventHandlers")
        .and_then(Value::as_array)
        .map(|a| !a.is_empty())
        .unwrap_or(false)
    {
        warnings.push(format!("{}: EEZ event handlers were not imported; connect a TinyUI application callback manually.", id));
    }
    if node
        .get("children")
        .and_then(Value::as_array)
        .map(|a| !a.is_empty())
        .unwrap_or(false)
    {
        warnings.push(format!(
            "{}: child widgets are imported separately as individual widgets.",
            id
        ));
    }
    Some(widget)
}

fn walk(
    node: &Value,
    offset_x: i64,
    offset_y: i64,
    widgets: &mut Vec<Widget>,
    warnings: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
    skipped: &mut usize,
) {
    let source_type = node.get("type").and_then(Value::as_str).unwrap_or("");
    let is_widget = source_type.starts_with("LVGL") && source_type.ends_with("Widget");
    if is_widget {
        if let Some(id) = node.get("objID").and_then(Value::as_str) {
            if seen.insert(id.to_string()) {
                if let Some(widget) = map_widget(node, offset_x, offset_y, warnings) {
                    widgets.push(widget);
                } else {
                    *skipped += 1;
                    warnings.push(format!(
                        "Skipped unsupported EEZ widget type: {source_type}"
                    ));
                }
            }
        }
    }
    let child_offset_x = if is_widget {
        offset_x + number(node, "left", 0)
    } else {
        offset_x
    };
    let child_offset_y = if is_widget {
        offset_y + number(node, "top", 0)
    } else {
        offset_y
    };
    match node {
        Value::Array(items) => {
            for item in items {
                walk(item, offset_x, offset_y, widgets, warnings, seen, skipped);
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                let (next_x, next_y) = if key == "children" || key == "components" {
                    (child_offset_x, child_offset_y)
                } else {
                    (offset_x, offset_y)
                };
                walk(value, next_x, next_y, widgets, warnings, seen, skipped);
            }
        }
        _ => {}
    }
}

pub fn import_eez_lvgl(source: &Value) -> Result<ImportResult, String> {
    if !source.is_object() {
        return Err("The selected file is not an EEZ project JSON object.".into());
    }
    if let Some(project_type) = source
        .pointer("/settings/general/projectType")
        .and_then(Value::as_str)
    {
        if project_type != "lvgl" {
            return Err(format!(
                "This importer supports EEZ LVGL projects only (found '{project_type}')."
            ));
        }
    }
    let mut widgets = Vec::new();
    let mut warnings = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut skipped = 0;
    walk(
        source,
        0,
        0,
        &mut widgets,
        &mut warnings,
        &mut seen,
        &mut skipped,
    );
    if widgets.is_empty() {
        return Err("No supported EEZ LVGL widgets were found. This importer currently supports Label, Button, Slider, Switch, Bar and Arc.".into());
    }
    Ok(ImportResult {
        imported: widgets.len(),
        skipped,
        widgets,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WidgetKind;
    #[test]
    fn imports_known_lvgl_widgets_and_reports_unsupported_types() {
        let source: Value = serde_json::from_str(r##"{"settings":{"general":{"projectType":"lvgl"}},"userPages":[{"components":[{"type":"LVGLLabelWidget","objID":"label-1","left":12,"top":18,"width":90,"height":24,"text":"Hello","textType":"literal"},{"type":"LVGLArcWidget","objID":"arc-1","left":100,"top":40,"width":80,"height":80,"rangeMin":10,"rangeMax":90,"value":50},{"type":"LVGLImageWidget","objID":"image-1"}]}]}"##).unwrap();
        let result = import_eez_lvgl(&source).unwrap();
        assert_eq!(result.imported, 2);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.widgets[0].text, "Hello");
        assert_eq!(result.widgets[1].min_value, 10);
        assert_eq!(result.widgets[1].max_value, 90);
        assert!(matches!(result.widgets[1].kind, WidgetKind::Arc));
    }
    #[test]
    fn imports_nested_widget_coordinates_relative_to_parent() {
        let source: Value = serde_json::from_str(r##"{"settings":{"general":{"projectType":"lvgl"}},"userPages":[{"components":[{"type":"LVGLButtonWidget","objID":"button","left":40,"top":50,"width":100,"height":40,"children":[{"type":"LVGLLabelWidget","objID":"child-label","left":5,"top":7,"width":60,"height":20,"text":"OK"}]}]}]}"##).unwrap();
        let result = import_eez_lvgl(&source).unwrap();
        let child = result
            .widgets
            .iter()
            .find(|widget| widget.text == "OK")
            .unwrap();
        assert_eq!((child.x, child.y), (45, 57));
    }

    #[test]
    fn rejects_non_lvgl_project() {
        let source: Value = serde_json::from_str(
            r##"{"settings":{"general":{"projectType":"dashboard"}},"userPages":[]}"##,
        )
        .unwrap();
        assert!(import_eez_lvgl(&source).is_err());
    }
}
