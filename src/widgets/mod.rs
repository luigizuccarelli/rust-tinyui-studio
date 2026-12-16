//! Built-in widget registry and the small contract shared by editor services.
//!
//! v0.7 uses the registry as the single lookup point for widget metadata,
//! defaults, validation, and LVGL code generation. The project model writes
//! the versioned geometry/appearance/properties JSON shape while accepting
//! legacy flat widget objects. SVG preview remains in the browser for now.

mod arc;
mod bar;
mod button;
pub mod codegen;
mod container;
pub mod external;
mod icon;
mod label;
mod slider;
mod switch;

use std::collections::HashMap;

use crate::model::{Widget, WidgetKind};

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct WidgetMetadata {
    pub type_id: &'static str,
    pub display_name: &'static str,
    pub category: &'static str,
}

/// The built-in widget contract. Keep this intentionally small.
pub trait WidgetPlugin: Send + Sync {
    fn metadata(&self) -> WidgetMetadata;
    fn defaults(&self, id: &str) -> Widget;
    fn validate(&self, widget: &Widget) -> Result<(), String>;
    fn generate_lvgl(
        &self,
        out: &mut String,
        widget: &Widget,
        variable: &str,
        parent: &str,
    ) -> Result<(), String>;
}

/// Unicode code point of a curated Font Awesome 4.7 icon glyph.
pub fn icon_codepoint(name: &str) -> Option<u32> {
    icon::codepoint(name)
}

pub struct WidgetRegistry {
    plugins: HashMap<&'static str, Box<dyn WidgetPlugin>>,
}

impl WidgetRegistry {
    pub fn builtins() -> Self {
        let mut registry = Self {
            plugins: HashMap::new(),
        };
        registry.register(Box::new(label::LabelWidget));
        registry.register(Box::new(button::ButtonWidget));
        registry.register(Box::new(slider::SliderWidget));
        registry.register(Box::new(switch::SwitchWidget));
        registry.register(Box::new(bar::BarWidget));
        registry.register(Box::new(arc::ArcWidget));
        registry.register(Box::new(icon::IconWidget));
        registry.register(Box::new(container::ContainerWidget));
        registry
    }

    fn register(&mut self, plugin: Box<dyn WidgetPlugin>) {
        self.plugins.insert(plugin.metadata().type_id, plugin);
    }

    pub fn plugin(&self, type_id: &str) -> Option<&dyn WidgetPlugin> {
        self.plugins.get(type_id).map(Box::as_ref)
    }

    pub fn plugin_for(&self, kind: &WidgetKind) -> Result<&dyn WidgetPlugin, String> {
        let type_id = kind.as_str();
        self.plugin(type_id)
            .ok_or_else(|| format!("Unsupported widget type '{type_id}'"))
    }

    pub fn default_widget(&self, type_id: &str, id: &str) -> Result<Widget, String> {
        let plugin = self
            .plugin(type_id)
            .ok_or_else(|| format!("Unknown widget type '{type_id}'"))?;
        Ok(plugin.defaults(id))
    }

    /// Validate and generate one widget through its registered implementation.
    pub fn generate_widget(
        &self,
        type_id: &str,
        out: &mut String,
        widget: &Widget,
        variable: &str,
        parent: &str,
    ) -> Result<(), String> {
        let plugin = self
            .plugin(type_id)
            .ok_or_else(|| format!("Unsupported widget type '{type_id}'"))?;
        plugin.validate(widget)?;
        plugin.generate_lvgl(out, widget, variable, parent)
    }

    pub fn metadata(&self) -> Vec<WidgetMetadata> {
        let mut items: Vec<_> = self.plugins.values().map(|p| p.metadata()).collect();
        items.sort_by_key(|item| item.type_id);
        items
    }
}

impl WidgetKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            WidgetKind::Label => "label",
            WidgetKind::Button => "button",
            WidgetKind::Slider => "slider",
            WidgetKind::Switch => "switch",
            WidgetKind::Bar => "bar",
            WidgetKind::Arc => "arc",
            WidgetKind::Icon => "icon",
            WidgetKind::Container => "container",
            WidgetKind::External(_) => "external",
        }
    }
}

impl Default for WidgetRegistry {
    fn default() -> Self {
        Self::builtins()
    }
}

#[cfg(test)]
mod tests {
    use super::WidgetRegistry;

    #[test]
    fn built_in_registry_contains_label_and_button() {
        let registry = WidgetRegistry::builtins();
        let ids: Vec<_> = registry
            .metadata()
            .into_iter()
            .map(|item| item.type_id)
            .collect();
        assert_eq!(
            ids,
            vec![
                "arc",
                "bar",
                "button",
                "container",
                "icon",
                "label",
                "slider",
                "switch"
            ]
        );
    }

    #[test]
    fn registry_contains_slider_switch_and_bar() {
        let registry = WidgetRegistry::builtins();
        for kind in ["slider", "switch", "bar", "arc", "icon", "container"] {
            let widget = registry.default_widget(kind, "test_widget").unwrap();
            assert_eq!(widget.kind.as_str(), kind);
        }
    }

    #[test]
    fn registry_supplies_default_widgets() {
        let registry = WidgetRegistry::builtins();
        let label = registry.default_widget("label", "label_test").unwrap();
        let button = registry.default_widget("button", "button_test").unwrap();
        assert_eq!(label.id, "label_test");
        assert_eq!(label.kind.as_str(), "label");
        assert_eq!(button.kind.as_str(), "button");
    }
}
