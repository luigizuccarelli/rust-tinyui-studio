use super::codegen::{c_comment, validate_common};
use super::{WidgetMetadata, WidgetPlugin};
use crate::model::{Widget, WidgetKind};

pub struct ContainerWidget;

impl WidgetPlugin for ContainerWidget {
    fn metadata(&self) -> WidgetMetadata {
        WidgetMetadata {
            type_id: "container",
            display_name: "Container",
            category: "Layout",
        }
    }

    fn defaults(&self, id: &str) -> Widget {
        Widget {
            id: id.into(),
            kind: WidgetKind::Container,
            x: 24,
            y: 24,
            width: 220,
            height: 140,
            text: String::new(),
            color: "#202b3b".into(),
            text_color: "#ffffff".into(),
            font_size: 0,
            text_align: "left".into(),
            padding: 8,
            border_width: 1,
            border_color: "#475569".into(),
            radius: 10,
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
        let (background, _, border) = validate_common(widget)?;
        out.push_str(&format!(
            "    /* Container panel: {} */\n    lv_obj_t *{var} = lv_obj_create({parent});\n    lv_obj_set_pos({var}, {}, {});\n    lv_obj_set_size({var}, {}, {});\n    lv_obj_set_style_bg_color({var}, lv_color_hex(0x{background:06x}), LV_PART_MAIN);\n    lv_obj_set_style_bg_opa({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_border_color({var}, lv_color_hex(0x{border:06x}), LV_PART_MAIN);\n    lv_obj_set_style_border_width({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_radius({var}, {}, LV_PART_MAIN);\n    lv_obj_set_style_pad_all({var}, {}, LV_PART_MAIN);\n\n",
            c_comment(&widget.id), widget.x, widget.y, widget.width, widget.height, widget.bg_opacity, widget.border_width, widget.radius, widget.padding
        ));
        Ok(())
    }
}
