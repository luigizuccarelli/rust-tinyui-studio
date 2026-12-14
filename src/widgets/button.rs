use super::codegen::{c_comment, c_string, emit_font_and_align, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct ButtonWidget;

impl WidgetPlugin for ButtonWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "button",
            display_name: "Button",
            category: "Basic",
        }
    }

    fn defaults(&self, id: &str) -> Widget {
        Widget {
            id: id.into(),
            kind: WidgetKind::Button,
            x: 24,
            y: 88,
            width: 150,
            height: 52,
            text: "Button".into(),
            color: "#2563eb".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "center".into(),
            padding: 8,
            border_width: 0,
            border_color: "#000000".into(),
            radius: 7,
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
        validate_common(widget).map(|_| ())
    }

    fn generate_lvgl(
        &self,
        out: &mut String,
        widget: &Widget,
        var: &str,
        parent: &str,
    ) -> Result<(), String> {
        let (primary, text_color, border_color) = validate_common(widget)?;
        let text = c_string(&widget.text);
        let label_var = format!("{var}_label");
        out.push_str(&format!(
            "    /* Button: {} */\n    lv_obj_t *{var} = lv_button_create({parent});\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n    lv_obj_set_style_bg_color({var}, lv_color_hex(0x{primary:06x}), LV_PART_MAIN);\n    lv_obj_set_style_bg_opa({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_radius({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_border_width({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_border_color({var}, lv_color_hex(0x{border_color:06x}), LV_PART_MAIN);\n    lv_obj_set_style_pad_all({var}, {}, LV_PART_MAIN);\n    lv_obj_t *{label_var} = lv_label_create({var});\n    lv_label_set_text({label_var}, \"{text}\");\n    lv_obj_set_style_text_color({label_var}, lv_color_hex(0x{text_color:06x}), LV_PART_MAIN);\n    lv_obj_set_style_text_opa({label_var}, {}, LV_PART_MAIN);\n",
            c_comment(&widget.id), widget.x, widget.y, widget.width, widget.height,
            widget.bg_opacity, widget.radius, widget.border_width, widget.padding, widget.text_opacity
        ));
        emit_font_and_align(out, &label_var, widget)?;
        out.push_str(&format!("    lv_obj_center({label_var});\n\n"));
        Ok(())
    }
}
