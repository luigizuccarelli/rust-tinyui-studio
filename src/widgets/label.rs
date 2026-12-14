use super::codegen::{c_comment, c_string, emit_font_and_align, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct LabelWidget;

impl WidgetPlugin for LabelWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "label",
            display_name: "Label",
            category: "Basic",
        }
    }

    fn defaults(&self, id: &str) -> Widget {
        Widget {
            id: id.into(),
            kind: WidgetKind::Label,
            x: 24,
            y: 24,
            width: 190,
            height: 32,
            text: "New label".into(),
            color: "#f4f4f5".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "left".into(),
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
        let (primary, background, border) = validate_common(widget)?;
        let text = c_string(&widget.text);
        out.push_str(&format!(
            "    /* Label: {} */\n    lv_obj_t *{var} = lv_label_create({parent});\n    lv_label_set_text({var}, \"{text}\");\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n",
            c_comment(&widget.id), widget.x, widget.y, widget.width, widget.height
        ));
        out.push_str(&format!(
            "    lv_obj_set_style_text_color({var}, lv_color_hex(0x{primary:06x}), LV_PART_MAIN);\n    lv_obj_set_style_text_opa({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_bg_color({var}, lv_color_hex(0x{background:06x}), LV_PART_MAIN);\n    lv_obj_set_style_bg_opa({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_pad_all({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_border_width({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_border_color({var}, lv_color_hex(0x{border:06x}), LV_PART_MAIN);\n    lv_obj_set_style_radius({var}, {}, LV_PART_MAIN);\n",
            widget.text_opacity, widget.bg_opacity, widget.padding, widget.border_width, widget.radius
        ));
        emit_font_and_align(out, var, widget)?;
        out.push('\n');
        Ok(())
    }
}
