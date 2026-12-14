use crate::model::Widget;

pub fn parse_color(value: &str) -> Option<u32> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

pub fn c_string(value: &str) -> String {
    let mut result = String::new();
    for ch in value.chars() {
        match ch {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            ch if ch.is_control() => result.push(' '),
            ch => result.push(ch),
        }
    }
    result
}

pub fn c_comment(value: &str) -> String {
    value.replace("*/", "* /").replace('\n', " ")
}

pub fn emit_font_and_align(out: &mut String, var: &str, widget: &Widget) -> Result<(), String> {
    let align = match widget.text_align.as_str() {
        "left" => "LV_TEXT_ALIGN_LEFT",
        "center" => "LV_TEXT_ALIGN_CENTER",
        "right" => "LV_TEXT_ALIGN_RIGHT",
        _ => return Err(format!("Widget '{}' has invalid text alignment", widget.id)),
    };
    if widget.font_size == 0 {
        out.push_str(&format!(
            "    lv_obj_set_style_text_font({var}, LV_FONT_DEFAULT, LV_PART_MAIN);\n"
        ));
    } else {
        let allowed = [8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32];
        if !allowed.contains(&widget.font_size) {
            return Err(format!(
                "Widget '{}' has unsupported font size {}",
                widget.id, widget.font_size
            ));
        }
        out.push_str(&format!(
            "    lv_obj_set_style_text_font({var}, &lv_font_montserrat_{}, LV_PART_MAIN);\n",
            widget.font_size
        ));
    }
    out.push_str(&format!(
        "    lv_obj_set_style_text_align({var}, {align}, LV_PART_MAIN);\n"
    ));
    Ok(())
}

pub fn validate_common(widget: &Widget) -> Result<(u32, u32, u32), String> {
    let primary = parse_color(&widget.color).ok_or_else(|| {
        format!(
            "Widget '{}' has invalid color '{}'",
            widget.id, widget.color
        )
    })?;
    let text = parse_color(&widget.text_color).ok_or_else(|| {
        format!(
            "Widget '{}' has invalid text color '{}'",
            widget.id, widget.text_color
        )
    })?;
    let border = parse_color(&widget.border_color).ok_or_else(|| {
        format!(
            "Widget '{}' has invalid border color '{}'",
            widget.id, widget.border_color
        )
    })?;
    if widget.width == 0 || widget.height == 0 {
        return Err(format!(
            "Widget '{}' dimensions must be positive",
            widget.id
        ));
    }
    if !["left", "center", "right"].contains(&widget.text_align.as_str()) {
        return Err(format!("Widget '{}' has invalid text alignment", widget.id));
    }
    let allowed = [0, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32];
    if !allowed.contains(&widget.font_size) {
        return Err(format!(
            "Widget '{}' has unsupported font size {}",
            widget.id, widget.font_size
        ));
    }
    Ok((primary, text, border))
}

#[cfg(test)]
mod font_size_tests {
    use super::emit_font_and_align;
    use crate::model::Widget;

    fn widget_with_font_size(size: u16) -> Widget {
        let mut widget = crate::widgets::WidgetRegistry::builtins()
            .default_widget("label", "small_font_test")
            .unwrap();
        widget.font_size = size;
        widget
    }

    #[test]
    fn emits_montserrat_8_and_10_fonts() {
        for size in [8, 10] {
            let widget = widget_with_font_size(size);
            let mut output = String::new();
            emit_font_and_align(&mut output, "test_label", &widget).unwrap();
            assert!(output.contains(&format!("lv_font_montserrat_{size}")));
        }
    }
}
