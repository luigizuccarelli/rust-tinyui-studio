use super::codegen::{c_comment, parse_color, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct IconWidget;

#[allow(unused)]
pub const ICON_NAMES: &[&str] = &[
    "home",
    "heart",
    "wifi",
    "battery-full",
    "thermometer-half",
    "cog",
    "bell",
    "check",
    "times",
    "arrow-up",
    "arrow-down",
    "plus",
    "minus",
    "user",
    "cloud",
    "lock",
    "unlock",
    "play",
    "pause",
    "stop",
    "refresh",
    "exclamation-triangle",
    "power-off",
    "bluetooth",
    "signal",
    "tachometer",
    "lightbulb-o",
];

pub fn codepoint(name: &str) -> Option<u32> {
    let value = match name {
        "home" => 61461,
        "heart" => 61444,
        "wifi" => 61931,
        "battery-full" => 62016,
        "thermometer-half" => 62153,
        "cog" => 61459,
        "bell" => 61683,
        "check" => 61452,
        "times" => 61453,
        "arrow-up" => 61538,
        "arrow-down" => 61539,
        "plus" => 61543,
        "minus" => 61544,
        "user" => 61447,
        "cloud" => 61634,
        "lock" => 61475,
        "unlock" => 61596,
        "play" => 61515,
        "pause" => 61516,
        "stop" => 61517,
        "refresh" => 61473,
        "exclamation-triangle" => 61553,
        "power-off" => 61457,
        "bluetooth" => 62099,
        "signal" => 61458,
        "tachometer" => 61668,
        "lightbulb-o" => 61675,
        _ => return None,
    };
    alpha_bitmap(name).map(|_| value)
}

pub fn alpha_bitmap(name: &str) -> Option<&'static [u8]> {
    match name {
        "home" => Some(include_bytes!("icon_data/home.bin")),
        "heart" => Some(include_bytes!("icon_data/heart.bin")),
        "wifi" => Some(include_bytes!("icon_data/wifi.bin")),
        "battery-full" => Some(include_bytes!("icon_data/battery-full.bin")),
        "thermometer-half" => Some(include_bytes!("icon_data/thermometer-half.bin")),
        "cog" => Some(include_bytes!("icon_data/cog.bin")),
        "bell" => Some(include_bytes!("icon_data/bell.bin")),
        "check" => Some(include_bytes!("icon_data/check.bin")),
        "times" => Some(include_bytes!("icon_data/times.bin")),
        "arrow-up" => Some(include_bytes!("icon_data/arrow-up.bin")),
        "arrow-down" => Some(include_bytes!("icon_data/arrow-down.bin")),
        "plus" => Some(include_bytes!("icon_data/plus.bin")),
        "minus" => Some(include_bytes!("icon_data/minus.bin")),
        "user" => Some(include_bytes!("icon_data/user.bin")),
        "cloud" => Some(include_bytes!("icon_data/cloud.bin")),
        "lock" => Some(include_bytes!("icon_data/lock.bin")),
        "unlock" => Some(include_bytes!("icon_data/unlock.bin")),
        "play" => Some(include_bytes!("icon_data/play.bin")),
        "pause" => Some(include_bytes!("icon_data/pause.bin")),
        "stop" => Some(include_bytes!("icon_data/stop.bin")),
        "refresh" => Some(include_bytes!("icon_data/refresh.bin")),
        "exclamation-triangle" => Some(include_bytes!("icon_data/exclamation-triangle.bin")),
        "power-off" => Some(include_bytes!("icon_data/power-off.bin")),
        "bluetooth" => Some(include_bytes!("icon_data/bluetooth.bin")),
        "signal" => Some(include_bytes!("icon_data/signal.bin")),
        "tachometer" => Some(include_bytes!("icon_data/tachometer.bin")),
        "lightbulb-o" => Some(include_bytes!("icon_data/lightbulb-o.bin")),
        _ => None,
    }
}

impl WidgetPlugin for IconWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "icon",
            display_name: "Icon",
            category: "Basic",
        }
    }

    fn defaults(&self, id: &str) -> Widget {
        let mut properties = serde_json::Map::new();
        properties.insert("icon_name".into(), serde_json::Value::String("home".into()));
        Widget {
            id: id.into(),
            kind: WidgetKind::Icon,
            x: 24,
            y: 24,
            width: 48,
            height: 48,
            text: String::new(),
            color: "#f4f4f5".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "center".into(),
            padding: 0,
            border_width: 0,
            border_color: "#000000".into(),
            radius: 0,
            bg_opacity: 0,
            text_opacity: 255,
            value: 0,
            min_value: 0,
            max_value: 100,
            checked: false,
            custom_properties: properties,
            event_handler: String::new(),
        }
    }

    fn validate(&self, widget: &Widget) -> Result<(), String> {
        validate_common(widget)?;
        let name = widget
            .custom_properties
            .get("icon_name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("Widget '{}' has no icon selected", widget.id))?;
        if alpha_bitmap(name).is_none() {
            return Err(format!(
                "Widget '{}' uses an unsupported Font Awesome icon '{}'",
                widget.id, name
            ));
        }
        Ok(())
    }

    fn generate_lvgl(
        &self,
        out: &mut String,
        widget: &Widget,
        var: &str,
        parent: &str,
    ) -> Result<(), String> {
        self.validate(widget)?;
        let name = widget.custom_properties["icon_name"].as_str().unwrap();
        let data = alpha_bitmap(name).unwrap();
        let color = parse_color(&widget.color)
            .ok_or_else(|| format!("Widget {} has invalid icon color", widget.id))?;
        let data_name = format!("tinyui_icon_data_{}", icon_identifier(&widget.id));
        let desc_name = format!("tinyui_icon_desc_{}", icon_identifier(&widget.id));
        out.push_str(&format!(
            "    /* Font Awesome icon: {} */\n",
            c_comment(name)
        ));
        out.push_str(&format!(
            "    static const uint8_t {data_name}[{}] = {{\n        ",
            data.len()
        ));
        for (i, byte) in data.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!("0x{byte:02X}"));
            if (i + 1) % 16 == 0 && i + 1 < data.len() {
                out.push_str("\n        ");
            }
        }
        out.push_str(&format!("\n    }};\n    static const lv_image_dsc_t {desc_name} = {{\n        .header = {{ .magic = LV_IMAGE_HEADER_MAGIC, .cf = LV_COLOR_FORMAT_A8, .w = 32, .h = 32, .stride = 32 }},\n        .data_size = {},\n        .data = {data_name}\n    }};\n", data.len()));
        out.push_str(&format!("    lv_obj_t *{var} = lv_image_create({parent});\n    lv_image_set_src({var}, &{desc_name});\n    lv_image_set_scale_x({var}, (uint16_t)({} * 256 / 32));\n    lv_image_set_scale_y({var}, (uint16_t)({} * 256 / 32));\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_style_image_recolor({var}, lv_color_hex(0x{color:06x}), LV_PART_MAIN);\n    lv_obj_set_style_image_recolor_opa({var}, LV_OPA_COVER, LV_PART_MAIN);\n\n",
            widget.width, widget.height, widget.x, widget.y));
        Ok(())
    }
}

fn icon_identifier(value: &str) -> String {
    let mut result = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            result.push(ch);
        } else {
            result.push('_');
        }
    }
    if result.is_empty() || result.chars().next().unwrap().is_ascii_digit() {
        result.insert_str(0, "icon_");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{alpha_bitmap, ICON_NAMES};

    #[test]
    fn curated_icons_have_32_by_32_alpha_bitmaps() {
        assert!(ICON_NAMES.len() >= 20);
        for name in ICON_NAMES {
            assert_eq!(alpha_bitmap(name).map(|data| data.len()), Some(32 * 32));
        }
    }

    #[test]
    fn unknown_icon_is_rejected() {
        assert!(alpha_bitmap("not-a-real-icon").is_none());
    }
}
