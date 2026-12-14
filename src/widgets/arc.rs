use super::codegen::{c_comment, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct ArcWidget;
impl WidgetPlugin for ArcWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "arc",
            display_name: "Arc",
            category: "Indicator",
        }
    }
    fn defaults(&self, id: &str) -> Widget {
        let mut properties = serde_json::Map::new();
        properties.insert("start_angle".into(), serde_json::Value::from(135));
        properties.insert("end_angle".into(), serde_json::Value::from(45));
        properties.insert("rotation".into(), serde_json::Value::from(0));
        Widget {
            id: id.into(),
            kind: WidgetKind::Arc,
            x: 24,
            y: 80,
            width: 120,
            height: 120,
            text: String::new(),
            color: "#2563eb".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "center".into(),
            padding: 0,
            border_width: 0,
            border_color: "#000000".into(),
            radius: 0,
            bg_opacity: 0,
            text_opacity: 255,
            value: 50,
            min_value: 0,
            max_value: 100,
            checked: false,
            custom_properties: properties,
            event_handler: String::new(),
        }
    }
    fn validate(&self, widget: &Widget) -> Result<(), String> {
        validate_common(widget)?;
        if widget.min_value >= widget.max_value {
            return Err(format!(
                "Widget '{}' minimum must be below maximum",
                widget.id
            ));
        }
        if widget.value < widget.min_value || widget.value > widget.max_value {
            return Err(format!("Widget '{}' value is outside its range", widget.id));
        }
        for key in ["start_angle", "end_angle", "rotation"] {
            let value = widget
                .custom_properties
                .get(key)
                .and_then(serde_json::Value::as_i64)
                .ok_or_else(|| {
                    format!("Widget '{}' has invalid Arc property '{}'.", widget.id, key)
                })?;
            if !(0..=360).contains(&value) {
                return Err(format!(
                    "Widget '{}' Arc property '{}' must be between 0 and 360",
                    widget.id, key
                ));
            }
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
        let start = widget.custom_properties["start_angle"].as_i64().unwrap();
        let end = widget.custom_properties["end_angle"].as_i64().unwrap();
        let rotation = widget.custom_properties["rotation"].as_i64().unwrap();
        let color = super::codegen::parse_color(&widget.color).unwrap();
        out.push_str(&format!("    /* Arc: {} */\n    lv_obj_t *{var} = lv_arc_create({parent});\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n    lv_arc_set_range({var}, {}, {});\n    lv_arc_set_bg_angles({var}, {start}, {end});\n    lv_arc_set_rotation({var}, {rotation});\n    lv_arc_set_value({var}, {});\n    lv_obj_set_style_arc_color({var}, lv_color_hex(0x{color:06x}), LV_PART_INDICATOR);\n\n", c_comment(&widget.id), widget.x, widget.y, widget.width, widget.height, widget.min_value, widget.max_value, widget.value));
        Ok(())
    }
}
