//! Safe, declarative external widget package discovery.
//!
//! Packages are data only: TinyUI Studio parses JSON manifests and recipes but
//! never loads or executes code from a package.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalWidgetManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default_size: DefaultSize,
    #[serde(default)]
    pub properties: Vec<PropertyDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultSize {
    pub width: u32,
    pub height: u32,
}
impl Default for DefaultSize {
    fn default() -> Self {
        Self {
            width: 120,
            height: 80,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyDefinition {
    pub name: String,
    #[serde(rename = "type")]
    pub property_type: String,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExternalWidgetPackage {
    pub manifest: ExternalWidgetManifest,
    pub preview: Value,
    pub generator: Value,
    pub package_dir: String,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn read_json(path: &Path) -> Result<Value, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&source).map_err(|e| format!("{}: invalid JSON: {e}", path.display()))
}

/// Load valid packages from `widgets/<package>/`. Invalid packages are
/// reported as errors rather than silently ignored.
pub fn load_packages(root: &Path) -> Result<Vec<ExternalWidgetPackage>, String> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|e| format!("{}: {e}", root.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    let mut packages = Vec::new();
    for dir in dirs {
        let manifest_value = read_json(&dir.join("manifest.json"))?;
        let manifest: ExternalWidgetManifest = serde_json::from_value(manifest_value)
            .map_err(|e| format!("{}: invalid manifest: {e}", dir.display()))?;
        if !valid_id(&manifest.id) {
            return Err(format!(
                "{}: id must use lowercase letters, digits, '-' or '_'",
                dir.display()
            ));
        }
        if manifest.name.trim().is_empty()
            || manifest.version.trim().is_empty()
            || manifest.category.trim().is_empty()
        {
            return Err(format!(
                "{}: name, version and category are required",
                dir.display()
            ));
        }
        if manifest.default_size.width == 0 || manifest.default_size.height == 0 {
            return Err(format!(
                "{}: default dimensions must be positive",
                dir.display()
            ));
        }
        for property in &manifest.properties {
            if property.name.trim().is_empty()
                || !["string", "number", "boolean", "color"]
                    .contains(&property.property_type.as_str())
            {
                return Err(format!(
                    "{}: property '{}' has an invalid name or unsupported type",
                    dir.display(),
                    property.name
                ));
            }
        }
        let preview = read_json(&dir.join("preview.json"))?;
        let generator = read_json(&dir.join("generator.json"))?;
        if !preview.is_object() || !generator.is_object() {
            return Err(format!(
                "{}: preview.json and generator.json must contain JSON objects",
                dir.display()
            ));
        }
        packages.push(ExternalWidgetPackage {
            manifest,
            preview,
            generator,
            package_dir: dir.to_string_lossy().into_owned(),
        });
    }
    Ok(packages)
}

/// Validate a widget instance against its package manifest.
pub fn validate_instance(
    package: &ExternalWidgetPackage,
    properties: &serde_json::Map<String, Value>,
) -> Result<(), String> {
    for definition in &package.manifest.properties {
        let value = properties
            .get(&definition.name)
            .or(definition.default.as_ref());
        if let Some(value) = value {
            let valid = match definition.property_type.as_str() {
                "string" => value.is_string(),
                "number" => value.is_number(),
                "boolean" => value.is_boolean(),
                "color" => value
                    .as_str()
                    .map(|s| {
                        s.len() == 7
                            && s.starts_with('#')
                            && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                    })
                    .unwrap_or(false),
                _ => false,
            };
            if !valid {
                return Err(format!(
                    "External widget '{}' property '{}' has an invalid value",
                    package.manifest.id, definition.name
                ));
            }
        }
    }
    Ok(())
}

/// Interpret only the fixed LVGL recipe v1 operations. Function names are allow-listed;
/// packages cannot inject C fragments or arbitrary expressions.
pub fn generate_recipe(
    package: &ExternalWidgetPackage,
    widget: &crate::model::Widget,
    out: &mut String,
    var: &str,
    parent: &str,
) -> Result<(), String> {
    validate_instance(package, &widget.custom_properties)?;
    let recipe = &package.generator;
    if recipe.get("generator").and_then(Value::as_str) != Some("lvgl-recipe-v1") {
        return Err(format!(
            "External widget '{}' uses an unsupported generator recipe",
            package.manifest.id
        ));
    }
    let create = recipe
        .get("create")
        .and_then(Value::as_str)
        .ok_or("Generator recipe is missing create")?;
    let allowed_create = ["lv_arc_create"];
    if !allowed_create.contains(&create) {
        return Err(format!(
            "Generator create function '{create}' is not allowed"
        ));
    }
    out.push_str(&format!("    /* External widget: {} */\n    lv_obj_t *{var} = {create}({parent});\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n", package.manifest.id, widget.x, widget.y, widget.width, widget.height));
    let setters = recipe
        .get("setters")
        .and_then(Value::as_array)
        .ok_or("Generator recipe setters must be an array")?;
    let allowed_setters = ["lv_arc_set_range", "lv_arc_set_value"];
    for setter in setters {
        let function = setter
            .get("function")
            .and_then(Value::as_str)
            .ok_or("Setter is missing function")?;
        if !allowed_setters.contains(&function) {
            return Err(format!("Generator setter '{function}' is not allowed"));
        }
        let args = setter
            .get("arguments")
            .and_then(Value::as_array)
            .ok_or("Setter arguments must be an array")?;
        let mut rendered = Vec::new();
        for arg in args {
            if let Some(number) = arg.as_i64() {
                rendered.push(number.to_string());
            } else if let Some(text) = arg.as_str() {
                let property = match text {
                    "${properties.value}" => "value",
                    "${properties.range_min}" => "range_min",
                    "${properties.range_max}" => "range_max",
                    _ => return Err("Unsupported generator property expression".into()),
                };
                let value = widget
                    .custom_properties
                    .get(property)
                    .and_then(Value::as_i64)
                    .ok_or_else(|| {
                        format!("External widget property '{property}' must be an integer")
                    })?;
                rendered.push(value.to_string());
            } else {
                return Err(
                    "Generator arguments must be integers or supported property expressions".into(),
                );
            }
        }
        out.push_str(&format!(
            "    {function}({var}, {});\n",
            rendered.join(", ")
        ));
    }
    out.push('\n');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_missing_package_directory() {
        assert!(
            load_packages(Path::new("this-directory-should-not-exist-tinyui"))
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn rejects_unsafe_package_ids() {
        assert!(!valid_id("../outside"));
        assert!(valid_id("analog-gauge_1"));
    }
}
