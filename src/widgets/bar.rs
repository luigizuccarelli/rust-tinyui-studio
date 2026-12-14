use super::codegen::{c_comment, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct BarWidget;
impl WidgetPlugin for BarWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "bar",
            display_name: "Bar",
            category: "Indicator",
        }
    }
    fn defaults(&self, id: &str) -> Widget {
        Widget {
            id: id.into(),
            kind: WidgetKind::Bar,
            x: 24,
            y: 150,
            width: 180,
            height: 24,
            text: "Bar".into(),
            color: "#16a34a".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "center".into(),
            padding: 4,
            border_width: 0,
            border_color: "#000000".into(),
            radius: 5,
            bg_opacity: 255,
            text_opacity: 255,
            value: 50,
            min_value: 0,
            max_value: 100,
            checked: false,
            custom_properties: serde_json::Map::new(),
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
        out.push_str(&format!("    /* Bar: {} */\n    lv_obj_t *{var} = lv_bar_create({parent});\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n    lv_bar_set_range({var}, {}, {});\n    lv_bar_set_value({var}, {}, LV_ANIM_OFF);\n    lv_obj_set_style_bg_color({var}, lv_color_hex(0x{:06x}), LV_PART_INDICATOR);\n\n", c_comment(&widget.id), widget.x, widget.y, widget.width, widget.height, widget.min_value, widget.max_value, widget.value, super::codegen::parse_color(&widget.color).unwrap()));
        Ok(())
    }
}
