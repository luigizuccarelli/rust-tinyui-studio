use serde::{de, ser::SerializeStruct, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    pub name: String,
    pub target: String,
    #[serde(default = "default_display")]
    pub display: Display,
    pub screens: Vec<Screen>,
}

fn default_format_version() -> u32 {
    2
}

fn default_display() -> Display {
    Display {
        width: 480,
        height: 320,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Display {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub widgets: Vec<Widget>,
}

/// Internal widget representation stays convenient for the editor and generators.
/// Serialization uses the v2 JSON shape; deserialization also accepts v1 flat widgets.
#[derive(Debug, Clone)]
pub struct Widget {
    pub id: String,
    pub kind: WidgetKind,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub text: String,
    pub color: String,
    pub text_color: String,
    pub font_size: u16,
    pub text_align: String,
    pub padding: u16,
    pub border_width: u16,
    pub border_color: String,
    pub radius: u16,
    pub bg_opacity: u8,
    pub text_opacity: u8,
    pub value: i32,
    pub min_value: i32,
    pub max_value: i32,
    pub checked: bool,
    pub custom_properties: serde_json::Map<String, Value>,
    pub event_handler: String,
}

#[derive(Debug, Clone)]
pub enum WidgetKind {
    Label,
    Button,
    Slider,
    Switch,
    Bar,
    Arc,
    Icon,
    Container,
    External(String),
}

impl Serialize for WidgetKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let value = match self {
            Self::Label => "label",
            Self::Button => "button",
            Self::Slider => "slider",
            Self::Switch => "switch",
            Self::Bar => "bar",
            Self::Arc => "arc",
            Self::Icon => "icon",
            Self::Container => "container",
            Self::External(id) => id.as_str(),
        };
        serializer.serialize_str(value)
    }
}
impl<'de> Deserialize<'de> for WidgetKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "label" => Self::Label,
            "button" => Self::Button,
            "slider" => Self::Slider,
            "switch" => Self::Switch,
            "bar" => Self::Bar,
            "arc" => Self::Arc,
            "icon" => Self::Icon,
            "container" => Self::Container,
            _ => Self::External(value),
        })
    }
}

impl Serialize for Widget {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("Widget", 6)?;
        state.serialize_field("id", &self.id)?;
        state.serialize_field("type", &self.kind)?;
        state.serialize_field(
            "geometry",
            &Geometry {
                x: self.x,
                y: self.y,
                width: self.width,
                height: self.height,
            },
        )?;
        state.serialize_field(
            "appearance",
            &Appearance {
                color: &self.color,
                text_color: &self.text_color,
                font_size: self.font_size,
                text_align: &self.text_align,
                padding: self.padding,
                border_width: self.border_width,
                border_color: &self.border_color,
                radius: self.radius,
                bg_opacity: self.bg_opacity,
                text_opacity: self.text_opacity,
            },
        )?;
        let mut properties = self.custom_properties.clone();
        if !matches!(&self.kind, WidgetKind::External(_)) {
            properties.insert("text".into(), Value::String(self.text.clone()));
            properties.insert("value".into(), Value::from(self.value));
            properties.insert("min_value".into(), Value::from(self.min_value));
            properties.insert("max_value".into(), Value::from(self.max_value));
            properties.insert("checked".into(), Value::Bool(self.checked));
        }
        state.serialize_field("properties", &properties)?;
        state.serialize_field(
            "events",
            &WidgetEvents {
                handler: &self.event_handler,
            },
        )?;
        state.end()
    }
}

#[derive(Serialize)]
struct Geometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}
#[derive(Serialize)]
struct Appearance<'a> {
    color: &'a str,
    text_color: &'a str,
    font_size: u16,
    text_align: &'a str,
    padding: u16,
    border_width: u16,
    border_color: &'a str,
    radius: u16,
    bg_opacity: u8,
    text_opacity: u8,
}
#[derive(Serialize)]
struct WidgetEvents<'a> {
    handler: &'a str,
}

impl<'de> Deserialize<'de> for Widget {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        // A named helper makes the borrow lifetime explicit; a closure here
        // cannot express the relationship between the input and returned reference.
        fn value_get<'a>(object: &'a Value, key: &str) -> Option<&'a Value> {
            object.get(key)
        }
        let string = |object: &Value, key: &str, fallback: &str| {
            value_get(object, key)
                .and_then(Value::as_str)
                .unwrap_or(fallback)
                .to_string()
        };
        let number = |object: &Value, key: &str, fallback: u64| {
            value_get(object, key)
                .and_then(Value::as_u64)
                .unwrap_or(fallback)
        };
        let geometry = value.get("geometry").unwrap_or(&value);
        let appearance = value.get("appearance").unwrap_or(&value);
        let properties = value.get("properties").unwrap_or(&value);
        let events = value.get("events").unwrap_or(&value);
        let kind: WidgetKind = serde_json::from_value(
            value
                .get("type")
                .cloned()
                .ok_or_else(|| de::Error::missing_field("type"))?,
        )
        .map_err(de::Error::custom)?;
        let is_button = matches!(
            &kind,
            WidgetKind::Button | WidgetKind::Switch | WidgetKind::Container
        );
        Ok(Self {
            id: string(&value, "id", ""),
            kind,
            x: value_get(geometry, "x")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
            y: value_get(geometry, "y")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
            width: number(geometry, "width", 100) as u32,
            height: number(geometry, "height", 32) as u32,
            text: string(properties, "text", ""),
            color: string(
                appearance,
                "color",
                if is_button { "#2563eb" } else { "#f4f4f5" },
            ),
            text_color: string(appearance, "text_color", "#ffffff"),
            font_size: number(appearance, "font_size", 0) as u16,
            text_align: string(
                appearance,
                "text_align",
                if is_button { "center" } else { "left" },
            ),
            padding: number(appearance, "padding", 0) as u16,
            border_width: number(appearance, "border_width", 0) as u16,
            border_color: string(appearance, "border_color", "#000000"),
            radius: number(appearance, "radius", if is_button { 7 } else { 0 }) as u16,
            bg_opacity: number(appearance, "bg_opacity", if is_button { 255 } else { 0 }) as u8,
            text_opacity: number(appearance, "text_opacity", 255) as u8,
            value: value_get(properties, "value")
                .and_then(Value::as_i64)
                .unwrap_or(50) as i32,
            min_value: value_get(properties, "min_value")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32,
            max_value: value_get(properties, "max_value")
                .and_then(Value::as_i64)
                .unwrap_or(100) as i32,
            checked: value_get(properties, "checked")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            custom_properties: properties.as_object().cloned().unwrap_or_default(),
            event_handler: string(events, "handler", ""),
        })
    }
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format_version: 2,
            name: "Hello Display".into(),
            target: "lvgl".into(),
            display: Display {
                width: 480,
                height: 320,
            },
            screens: vec![Screen {
                id: "main".into(),
                name: "Main Screen".into(),
                widgets: {
                    let registry = crate::widgets::WidgetRegistry::builtins();
                    let mut label = registry
                        .default_widget("label", "label_1")
                        .expect("built-in label");
                    label.width = 220;
                    label.height = 36;
                    label.text = "Hello ESP32".into();
                    let mut button = registry
                        .default_widget("button", "button_1")
                        .expect("built-in button");
                    button.text = "Press me".into();
                    vec![label, button]
                },
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_display_uses_legacy_default_dimensions() {
        let project: Project = serde_json::from_str(r#"{"name":"Legacy","target":"lvgl","screens":[{"id":"main","name":"Main","widgets":[]}]}"#).unwrap();
        assert_eq!(project.display.width, 480);
        assert_eq!(project.display.height, 320);
    }

    #[test]
    fn reads_legacy_flat_widget_and_serializes_v2_shape() {
        let legacy = r##"{
            "id":"title","type":"label","x":10,"y":20,"width":120,"height":30,
            "text":"Hello","color":"#ffffff","text_color":"#ffffff",
            "font_size":20,"text_align":"left","padding":2,"border_width":0,
            "border_color":"#000000","radius":0,"bg_opacity":0,"text_opacity":255
        }"##;
        let widget: Widget = serde_json::from_str(legacy).expect("legacy widget parses");
        assert_eq!(widget.text, "Hello");
        let value = serde_json::to_value(widget).expect("widget serializes");
        assert!(value.get("geometry").is_some());
        assert!(value.get("appearance").is_some());
        assert_eq!(value["properties"]["text"], "Hello");
        assert!(value.get("x").is_none());
    }

    #[test]
    fn round_trips_container_widget_type() {
        let registry = crate::widgets::WidgetRegistry::builtins();
        let container = registry.default_widget("container", "panel").unwrap();
        let json = serde_json::to_string(&container).unwrap();
        let parsed: Widget = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed.kind, WidgetKind::Container));
        assert_eq!(parsed.id, "panel");
    }

    #[test]
    fn round_trips_range_and_switch_properties() {
        let json = r##"{
            "id":"volume","type":"slider",
            "geometry":{"x":1,"y":2,"width":120,"height":24},
            "appearance":{"color":"#2563eb"},
            "properties":{"value":75,"min_value":-10,"max_value":90,"checked":true}
        }"##;
        let widget: Widget = serde_json::from_str(json).expect("range widget parses");
        assert_eq!(widget.value, 75);
        assert_eq!(widget.min_value, -10);
        assert_eq!(widget.max_value, 90);
        assert!(widget.checked);
        let value = serde_json::to_value(widget).expect("range widget serializes");
        assert_eq!(value["properties"]["value"], 75);
        assert_eq!(value["properties"]["min_value"], -10);
        assert_eq!(value["properties"]["checked"], true);
    }

    #[test]
    fn preserves_external_widget_type_and_properties() {
        let json = r##"{
            "id":"gauge_1","type":"analog-gauge",
            "geometry":{"x":8,"y":12,"width":120,"height":120},
            "appearance":{},
            "properties":{"value":64,"needle_color":"#ff0000"}
        }"##;
        let widget: Widget = serde_json::from_str(json).expect("external widget parses");
        assert!(matches!(&widget.kind, WidgetKind::External(id) if id == "analog-gauge"));
        assert_eq!(
            widget
                .custom_properties
                .get("value")
                .and_then(Value::as_i64),
            Some(64)
        );
        let saved = serde_json::to_value(widget).expect("external widget serializes");
        assert_eq!(saved["type"], "analog-gauge");
        assert_eq!(saved["properties"]["needle_color"], "#ff0000");
        assert_eq!(saved["properties"]["value"], 64);
    }

    #[test]
    fn round_trips_named_application_event_handler() {
        let json = r##"{
            "id":"power","type":"button",
            "geometry":{"x":1,"y":2,"width":100,"height":40},
            "appearance":{},
            "properties":{"text":"Power"},
            "events":{"handler":"ui_event_power_pressed"}
        }"##;
        let widget: Widget = serde_json::from_str(json).expect("widget parses");
        assert_eq!(widget.event_handler, "ui_event_power_pressed");
        let saved = serde_json::to_value(widget).expect("widget serializes");
        assert_eq!(saved["events"]["handler"], "ui_event_power_pressed");
    }

    #[test]
    fn reads_v2_widget_shape() {
        let current = r##"{
            "id":"action","type":"button",
            "geometry":{"x":4,"y":8,"width":90,"height":40},
            "appearance":{"color":"#2563eb","text_color":"#ffffff"},
            "properties":{"text":"Go"}
        }"##;
        let widget: Widget = serde_json::from_str(current).expect("v2 widget parses");
        assert_eq!(widget.x, 4);
        assert_eq!(widget.text, "Go");
        assert_eq!(widget.radius, 7);
    }
}
