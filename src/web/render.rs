use crate::generator::c_identifier;
use crate::model::{Project, Widget, WidgetKind};
use crate::widgets::external::ExternalWidgetPackage;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const WEB_CSS: &str = include_str!("../../static/web/tinyui_web.css");
pub const WEB_JS: &str = include_str!("../../static/web/tinyui_web.js");
pub const HTMX_JS: &str = include_str!("../../static/web/htmx.min.js");
pub const FONTAWESOME_WOFF2: &[u8] = include_bytes!("../../static/fonts/fontawesome-webfont.woff2");

#[derive(Debug, Clone)]
pub struct WebRenderOptions {
    pub asset_prefix: String,
    pub api_prefix: String,
}

impl WebRenderOptions {
    pub fn exported() -> Self {
        Self {
            asset_prefix: String::new(),
            api_prefix: "/api/tinyui".into(),
        }
    }

    pub fn preview() -> Self {
        Self {
            asset_prefix: "/web".into(),
            api_prefix: "/web/api/tinyui".into(),
        }
    }

    pub fn asset_url(&self, name: &str) -> String {
        let prefix = self.asset_prefix.trim_end_matches('/');
        if prefix.is_empty() {
            format!("./{name}")
        } else {
            format!("{prefix}/{name}")
        }
    }

    pub fn api_url(&self, path: &str) -> String {
        let prefix = self.api_prefix.trim_end_matches('/');
        let path = path.trim_start_matches('/');
        format!("{prefix}/{path}")
    }
}

pub struct RenderState<'a> {
    pub hidden: &'a HashSet<String>,
    pub disabled: &'a HashSet<String>,
    pub bg_overrides: &'a HashMap<String, String>,
    pub external_packages: &'a [ExternalWidgetPackage],
    pub active_screen: &'a str,
    pub revision: u64,
}

pub fn render_page(
    project: &Project,
    ctx: &RenderState,
    opts: &WebRenderOptions,
) -> Result<String, String> {
    let stage = render_stage(project, ctx, opts)?;
    let title = escape_html(&project.name);
    let css_url = escape_html(&opts.asset_url("tinyui_web.css"));
    let htmx_url = escape_html(&opts.asset_url("htmx.min.js"));
    let js_url = escape_html(&opts.asset_url("tinyui_web.js"));
    let api_prefix = escape_html(&opts.api_prefix);
    let revision = ctx.revision;
    Ok(format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} — TinyUI Web</title>
  <link rel="stylesheet" href="{css_url}">
  <script src="{htmx_url}" defer></script>
  <script src="{js_url}" defer></script>
</head>
<body class="tinyui-web-body" data-tinyui-api="{api_prefix}" data-tinyui-revision="{revision}">
  <noscript><p>TinyUI web target requires JavaScript enabled.</p></noscript>
  <main class="tinyui-web-shell">
{stage}
  </main>
  <div id="tinyui-status" class="tinyui-status" role="status" aria-live="polite" hidden></div>
</body>
</html>
"#
    ))
}

pub fn render_stage(
    project: &Project,
    ctx: &RenderState,
    opts: &WebRenderOptions,
) -> Result<String, String> {
    let mut out = String::new();
    out.push_str(&format!(
        "<div class=\"tinyui-stage\" id=\"tinyui-stage\" data-tinyui-display-width=\"{}\" data-tinyui-display-height=\"{}\" data-tinyui-active-screen=\"{}\">\n",
        project.display.width,
        project.display.height,
        escape_html(ctx.active_screen)
    ));
    for (index, screen) in project.screens.iter().enumerate() {
        let is_active = screen.id == ctx.active_screen;
        out.push_str(&format!(
            "  <div class=\"tinyui-screen\" id=\"tinyui-screen-{index}\" data-tinyui-screen=\"{}\" style=\"width:{}px;height:{}px\"{}>\n",
            escape_html(&screen.id),
            project.display.width,
            project.display.height,
            if is_active { "" } else { " hidden" }
        ));
        for widget in &screen.widgets {
            let html = render_widget_html(widget, ctx, opts, false)?;
            out.push_str("    ");
            out.push_str(&html);
            out.push('\n');
        }
        out.push_str("  </div>\n");
    }
    out.push_str("</div>");
    Ok(out)
}

pub fn render_widget_fragment(
    widget: &Widget,
    ctx: &RenderState,
    opts: &WebRenderOptions,
    oob: bool,
) -> Result<String, String> {
    render_widget_html(widget, ctx, opts, oob)
}

pub fn widget_dom_id(id: &str) -> String {
    format!("tinyui-widget-{}", c_identifier(id, "widget"))
}

fn render_widget_html(
    widget: &Widget,
    ctx: &RenderState,
    opts: &WebRenderOptions,
    oob: bool,
) -> Result<String, String> {
    let dom_id = widget_dom_id(&widget.id);
    let accessible_name = if widget.text.trim().is_empty() {
        widget.id.as_str()
    } else {
        widget.text.trim()
    };
    let type_name = match &widget.kind {
        WidgetKind::External(package_id) => package_id.clone(),
        _ => widget.kind.as_str().to_string(),
    };
    let class_name = match &widget.kind {
        WidgetKind::External(_) => "external",
        _ => widget.kind.as_str(),
    };
    let is_hidden = ctx.hidden.contains(&widget.id);
    let is_disabled = ctx.disabled.contains(&widget.id);
    let mut classes = format!("tinyui-widget tinyui-widget-{class_name}");
    if is_disabled {
        classes.push_str(" tinyui-disabled");
    }
    let mut attrs = format!(
        "id=\"{}\" class=\"{}\" data-tinyui-id=\"{}\" data-tinyui-type=\"{}\"",
        escape_html(&dom_id),
        classes,
        escape_html(&widget.id),
        escape_html(&type_name)
    );
    if is_hidden {
        attrs.push_str(" hidden");
    }
    if oob {
        attrs.push_str(" hx-swap-oob=\"outerHTML\"");
    }
    let base = format!(
        "left:{}px;top:{}px;width:{}px;height:{}px;",
        widget.x, widget.y, widget.width, widget.height
    );

    match &widget.kind {
        WidgetKind::Label => {
            let background = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or(&widget.text_color);
            let style = format!(
                "{base}color:{};background-color:{};border:{}px solid {};border-radius:{}px;padding:{}px;font-size:{};text-align:{};justify-content:{};",
                css_rgba(&widget.color, widget.text_opacity),
                css_rgba(background, widget.bg_opacity),
                widget.border_width,
                escape_html(&widget.border_color),
                widget.radius,
                widget.padding,
                label_font_size(widget, 20),
                escape_html(&widget.text_align),
                justify_content(&widget.text_align)
            );
            Ok(format!(
                "<div {attrs} style=\"{}\">{}</div>",
                escape_html(&style),
                escape_html(&widget.text)
            ))
        }
        WidgetKind::Button => {
            let background = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or(&widget.color);
            let style = format!(
                "{base}background-color:{};border:{}px solid {};border-radius:{}px;padding:{}px;justify-content:{};text-align:{};",
                css_rgba(background, widget.bg_opacity),
                widget.border_width,
                escape_html(&widget.border_color),
                widget.radius,
                widget.padding,
                justify_content(&widget.text_align),
                escape_html(&widget.text_align)
            );
            let label_style = format!(
                "color:{};font-size:{};text-align:{};",
                css_rgba(&widget.text_color, widget.text_opacity),
                label_font_size(widget, 16),
                escape_html(&widget.text_align)
            );
            let mut button_attrs =
                format!("{attrs} type=\"button\" style=\"{}\"", escape_html(&style));
            if is_disabled {
                button_attrs.push_str(" disabled aria-disabled=\"true\"");
            } else {
                let vals = serde_json::json!({
                    "widget": widget.id,
                    "event": "clicked"
                });
                button_attrs.push_str(&format!(
                    " data-tinyui-control=\"button\" hx-post=\"{}\" hx-vals=\"{}\" hx-target=\"#{}\" hx-swap=\"outerHTML\"",
                    escape_html(&opts.api_url("event")),
                    escape_html(&vals.to_string()),
                    escape_html(&dom_id)
                ));
            }
            Ok(format!(
                "<button {button_attrs}><span class=\"tinyui-button-label\" style=\"{}\">{}</span></button>",
                escape_html(&label_style),
                escape_html(&widget.text)
            ))
        }
        WidgetKind::Slider => {
            let ratio = ratio_of(widget.value, widget.min_value, widget.max_value);
            let track = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or("#d4d4d8");
            let radius = if widget.radius == 0 {
                999
            } else {
                widget.radius
            };
            let style = format!(
                "{base}--tinyui-ratio:{ratio:.4};--tinyui-color:{};--tinyui-track:{};--tinyui-radius:{}px;",
                escape_html(&widget.color),
                escape_html(track),
                radius
            );
            let disabled = if is_disabled { " disabled" } else { "" };
            Ok(format!(
                "<div {attrs} style=\"{}\"><div class=\"tinyui-slider-track\"><div class=\"tinyui-slider-fill\"></div></div><div class=\"tinyui-slider-thumb\"></div><input class=\"tinyui-slider-input\" data-tinyui-control=\"slider\" type=\"range\" min=\"{}\" max=\"{}\" step=\"1\" value=\"{}\" aria-label=\"{}\"{}></div>",
                escape_html(&style),
                widget.min_value,
                widget.max_value,
                widget.value,
                escape_html(accessible_name),
                disabled
            ))
        }
        WidgetKind::Switch => {
            let track_off = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or("#a1a1aa");
            let style = format!(
                "{base}--tinyui-color:{};--tinyui-track-off:{};",
                escape_html(&widget.color),
                escape_html(track_off)
            );
            let checked = if widget.checked { " checked" } else { "" };
            let disabled = if is_disabled { " disabled" } else { "" };
            Ok(format!(
                "<div {attrs} style=\"{}\"><label class=\"tinyui-switch\"><input class=\"tinyui-switch-input\" data-tinyui-control=\"switch\" type=\"checkbox\" role=\"switch\" aria-label=\"{}\"{checked}{disabled}><span class=\"tinyui-switch-track\"><span class=\"tinyui-switch-thumb\"></span></span></label></div>",
                escape_html(&style),
                escape_html(accessible_name)
            ))
        }
        WidgetKind::Bar => {
            let ratio = ratio_of(widget.value, widget.min_value, widget.max_value);
            let track = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or("#e4e4e7");
            let radius = if widget.radius == 0 { 4 } else { widget.radius };
            let style = format!(
                "{base}--tinyui-ratio:{ratio:.4};--tinyui-color:{};--tinyui-track:{};--tinyui-radius:{}px;",
                escape_html(&widget.color),
                escape_html(track),
                radius
            );
            Ok(format!(
                "<div {attrs} style=\"{}\"><div class=\"tinyui-bar-track\"><div class=\"tinyui-bar-fill\"></div></div></div>",
                escape_html(&style)
            ))
        }
        WidgetKind::Arc => {
            let start = custom_i64(widget, "start_angle", 135);
            let end = custom_i64(widget, "end_angle", 45);
            let rotation = custom_i64(widget, "rotation", 0);
            let mut span = ((end - start) % 360 + 360) % 360;
            if span == 0 {
                span = 360;
            }
            let width = widget.width as f64;
            let height = widget.height as f64;
            let cx = width / 2.0;
            let cy = height / 2.0;
            let radius = (width.min(height) / 2.0 - 12.0).max(8.0);
            let circumference = 2.0 * std::f64::consts::PI * radius;
            let span_fraction = span as f64 / 360.0;
            let ratio = ratio_of(widget.value, widget.min_value, widget.max_value);
            let track_dash = span_fraction * circumference;
            let indicator_dash = ratio * track_dash;
            let transform = format!("rotate({} {:.2} {:.2})", start + rotation, cx, cy);
            let track = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or("#d4d4d8");
            let style = base;
            let tabindex = if is_disabled { -1 } else { 0 };
            let disabled_attr = if is_disabled {
                " aria-disabled=\"true\""
            } else {
                ""
            };
            let extra = format!(
                " data-tinyui-control=\"arc\" data-width=\"{}\" data-height=\"{}\" data-start=\"{}\" data-end=\"{}\" data-rotation=\"{}\" data-min=\"{}\" data-max=\"{}\" data-value=\"{}\" data-circumference=\"{circumference:.4}\" data-span=\"{}\"",
                widget.width,
                widget.height,
                start,
                end,
                rotation,
                widget.min_value,
                widget.max_value,
                widget.value,
                span
            );
            let svg = format!(
                "<svg class=\"tinyui-arc-svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"slider\" tabindex=\"{}\" aria-label=\"{}\" aria-valuemin=\"{}\" aria-valuemax=\"{}\" aria-valuenow=\"{}\"{}><circle class=\"tinyui-arc-track\" cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"10\" stroke-dasharray=\"{track_dash:.2} {circumference:.2}\" transform=\"{transform}\"/><circle class=\"tinyui-arc-indicator\" cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"10\" stroke-linecap=\"round\" stroke-dasharray=\"{indicator_dash:.2} {circumference:.2}\" transform=\"{transform}\"/></svg>",
                widget.width,
                widget.height,
                widget.width,
                widget.height,
                tabindex,
                escape_html(accessible_name),
                widget.min_value,
                widget.max_value,
                widget.value,
                disabled_attr,
                escape_html(track),
                escape_html(&widget.color)
            );
            Ok(format!(
                "<div {attrs} style=\"{}\"{extra}>{svg}</div>",
                escape_html(&style)
            ))
        }
        WidgetKind::Icon => {
            let name = widget
                .custom_properties
                .get("icon_name")
                .and_then(Value::as_str)
                .unwrap_or("home");
            let codepoint = crate::widgets::icon_codepoint(name).ok_or_else(|| {
                format!(
                    "Widget '{}' uses unsupported Font Awesome icon '{}'",
                    widget.id, name
                )
            })?;
            let glyph_size = if widget.font_size == 0 {
                (widget.width.min(widget.height) as f64 * 0.82).max(12.0)
            } else {
                widget.font_size as f64
            };
            let background = ctx
                .bg_overrides
                .get(&widget.id)
                .map(|color| format!("background-color:{};", css_rgba(color, 255)))
                .unwrap_or_default();
            let style = format!(
                "{base}color:{};font-size:{glyph_size:.2}px;{background}",
                css_rgba(&widget.color, 255)
            );
            Ok(format!(
                "<div {attrs} style=\"{}\" role=\"img\" aria-label=\"{}\"><span class=\"tinyui-icon-glyph\" aria-hidden=\"true\">&#x{codepoint:x};</span></div>",
                escape_html(&style),
                escape_html(name)
            ))
        }
        WidgetKind::Container => {
            let background = ctx
                .bg_overrides
                .get(&widget.id)
                .map(String::as_str)
                .unwrap_or(&widget.color);
            let style = format!(
                "{base}background-color:{};border:{}px solid {};border-radius:{}px;padding:{}px;",
                css_rgba(background, widget.bg_opacity),
                widget.border_width,
                escape_html(&widget.border_color),
                widget.radius,
                widget.padding
            );
            Ok(format!(
                "<div {attrs} style=\"{}\"></div>",
                escape_html(&style)
            ))
        }
        WidgetKind::External(_) => {
            let svg = render_external_svg(widget, ctx)?;
            let style = match ctx.bg_overrides.get(&widget.id) {
                Some(background) => format!(
                    "{base}background-color:{};",
                    css_rgba(background, widget.bg_opacity)
                ),
                None => base,
            };
            Ok(format!(
                "<div {attrs} style=\"{}\" role=\"img\" aria-label=\"{}\">{svg}</div>",
                escape_html(&style),
                escape_html(accessible_name)
            ))
        }
    }
}

fn render_external_svg(widget: &Widget, ctx: &RenderState) -> Result<String, String> {
    let WidgetKind::External(package_id) = &widget.kind else {
        return Err(format!("Widget '{}' is not an external widget", widget.id));
    };
    let package = ctx
        .external_packages
        .iter()
        .find(|package| &package.manifest.id == package_id)
        .ok_or_else(|| format!("External widget package '{}' is not installed", package_id))?;
    let preview = &package.preview;
    if preview.get("renderer").and_then(Value::as_str) != Some("svg-primitives-v1") {
        return Err(format!(
            "Unsupported preview recipe for {}",
            package.manifest.id
        ));
    }
    let elements = preview
        .get("elements")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            format!(
                "Preview recipe for '{}' has no elements array",
                package.manifest.id
            )
        })?;
    let allowed_shapes = ["circle", "line", "rect"];
    let allowed_attrs = [
        "cx",
        "cy",
        "r",
        "x",
        "y",
        "x1",
        "y1",
        "x2",
        "y2",
        "width",
        "height",
        "rx",
        "fill",
        "stroke",
        "stroke_width",
        "opacity",
    ];
    let mut inner = String::new();
    for element in elements {
        let object = element.as_object().ok_or_else(|| {
            format!(
                "Preview element in '{}' must be an object",
                package.manifest.id
            )
        })?;
        let shape = object.get("shape").and_then(Value::as_str).ok_or_else(|| {
            format!(
                "Preview element in '{}' is missing shape",
                package.manifest.id
            )
        })?;
        if !allowed_shapes.contains(&shape) {
            return Err(format!("Unsupported SVG primitive: {shape}"));
        }
        let mut attrs = String::new();
        for (key, raw) in object {
            if key == "shape" {
                continue;
            }
            if !allowed_attrs.contains(&key.as_str()) {
                return Err(format!("Unsupported preview attribute: {key}"));
            }
            let value = resolve_preview_value(raw, widget, package)?;
            let attr_name = if key == "stroke_width" {
                "stroke-width"
            } else {
                key.as_str()
            };
            attrs.push_str(&format!(" {attr_name}=\"{}\"", escape_html(&value)));
        }
        inner.push_str(&format!("<{shape}{attrs}/>"));
    }
    let base_width = package.manifest.default_size.width.max(1);
    let base_height = package.manifest.default_size.height.max(1);
    Ok(format!(
        "<svg class=\"tinyui-external-svg\" viewBox=\"0 0 {base_width} {base_height}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{inner}</svg>",
        widget.width, widget.height
    ))
}

fn resolve_preview_value(
    raw: &Value,
    widget: &Widget,
    package: &ExternalWidgetPackage,
) -> Result<String, String> {
    if let Some(text) = raw.as_str() {
        if let Some(name) = text
            .strip_prefix("${properties.")
            .and_then(|rest| rest.strip_suffix('}'))
        {
            let value = widget.custom_properties.get(name).or_else(|| {
                package
                    .manifest
                    .properties
                    .iter()
                    .find(|definition| definition.name == name)
                    .and_then(|definition| definition.default.as_ref())
            });
            let value = value.ok_or_else(|| {
                format!(
                    "External widget '{}' is missing preview property '{}'",
                    widget.id, name
                )
            })?;
            return value_to_attr(value, &package.manifest.id, name);
        }
        return Ok(text.to_string());
    }
    value_to_attr(raw, &package.manifest.id, "value")
}

fn value_to_attr(value: &Value, package_id: &str, name: &str) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        Value::Bool(flag) => Ok(flag.to_string()),
        _ => Err(format!(
            "External widget package '{}' property '{}' cannot be rendered in SVG preview",
            package_id, name
        )),
    }
}

fn label_font_size(widget: &Widget, default: u16) -> String {
    let size = if widget.font_size == 0 {
        default
    } else {
        widget.font_size
    };
    format!("{size}px")
}

fn justify_content(align: &str) -> &'static str {
    match align {
        "center" => "center",
        "right" => "flex-end",
        _ => "flex-start",
    }
}

fn custom_i64(widget: &Widget, key: &str, fallback: i64) -> i64 {
    widget
        .custom_properties
        .get(key)
        .and_then(Value::as_i64)
        .unwrap_or(fallback)
}

fn ratio_of(value: i32, min_value: i32, max_value: i32) -> f64 {
    if max_value <= min_value {
        return 0.0;
    }
    ((value - min_value) as f64 / (max_value - min_value) as f64).clamp(0.0, 1.0)
}

pub fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((red, green, blue))
}

pub fn css_rgba(color: &str, opacity: u8) -> String {
    let (red, green, blue) = parse_hex_color(color).unwrap_or((0, 0, 0));
    format!(
        "rgba({red}, {green}, {blue}, {:.4})",
        opacity as f64 / 255.0
    )
}

/// Accept the same color values as the generated C runtime API without
/// requiring C syntax: `#rrggbb`, `0xrrggbb`, `rrggbb`, or a decimal integer.
pub fn normalize_color_arg(raw: &str) -> Option<String> {
    let value = raw.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Some(format!("#{}", hex.to_ascii_lowercase()));
        }
        return None;
    }
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        if !hex.is_empty() && hex.len() <= 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let number = u32::from_str_radix(hex, 16).ok()?;
            return Some(format!("#{number:06x}"));
        }
        return None;
    }
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        let number: u32 = value.parse().ok()?;
        if number <= 0x00ff_ffff {
            return Some(format!("#{number:06x}"));
        }
        return None;
    }
    if value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some(format!("#{}", value.to_ascii_lowercase()));
    }
    None
}

pub fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 16);
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '\u{0}' => escaped.push_str("&#0;"),
            _other => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::WidgetRegistry;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    fn exported_state() -> RenderState<'static> {
        // Leak small empty collections only in tests through statics.
        static HIDDEN: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
        static DISABLED: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
        static OVERRIDES: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
        static PACKAGES: std::sync::OnceLock<Vec<ExternalWidgetPackage>> =
            std::sync::OnceLock::new();
        RenderState {
            hidden: HIDDEN.get_or_init(HashSet::new),
            disabled: DISABLED.get_or_init(HashSet::new),
            bg_overrides: OVERRIDES.get_or_init(HashMap::new),
            external_packages: PACKAGES.get_or_init(Vec::new),
            active_screen: "main",
            revision: 7,
        }
    }

    #[test]
    fn exported_page_is_self_contained_and_renders_all_builtin_widgets() {
        let mut project = Project::default();
        let registry = WidgetRegistry::builtins();
        project.screens[0].widgets[0].text = "Hello <script>alert(1)</script>".into();
        let mut slider = registry.default_widget("slider", "volume").unwrap();
        slider.text = "Volume".into();
        slider.min_value = -20;
        slider.max_value = 80;
        slider.value = 35;
        let mut switch = registry.default_widget("switch", "wifi_toggle").unwrap();
        switch.checked = true;
        let mut bar = registry.default_widget("bar", "battery").unwrap();
        bar.value = 80;
        let arc = registry.default_widget("arc", "dial").unwrap();
        let icon = registry.default_widget("icon", "home_icon").unwrap();
        let container = registry.default_widget("container", "panel").unwrap();
        project.screens[0]
            .widgets
            .extend([slider, switch, bar, arc, icon, container]);

        let opts = WebRenderOptions::exported();
        let html = render_page(&project, &exported_state(), &opts).expect("page renders");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("href=\"./tinyui_web.css\""));
        assert!(html.contains("src=\"./htmx.min.js\""));
        assert!(html.contains("src=\"./tinyui_web.js\""));
        assert!(html.contains("data-tinyui-api=\"/api/tinyui\""));
        assert!(html.contains("data-tinyui-revision=\"7\""));
        assert!(!html.contains("unpkg.com"));
        assert!(html.contains("Hello &lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("hx-post=\"/api/tinyui/event\""));
        assert!(html.contains("hx-vals="));
        assert!(html.contains("data-tinyui-control=\"slider\""));
        assert!(html.contains("min=\"-20\" max=\"80\" step=\"1\" value=\"35\""));
        assert!(html.contains("data-tinyui-control=\"switch\""));
        assert!(html.contains(" checked"));
        assert!(html.contains("tinyui-bar-track"));
        assert!(html.contains("data-tinyui-control=\"arc\""));
        assert!(html.contains("data-start=\"135\" data-end=\"45\" data-rotation=\"0\""));
        assert!(html.contains("transform=\"rotate(135 "));
        assert!(html.contains("&#xf015;"));
        assert!(html.contains("tinyui-widget-container"));
    }

    #[test]
    fn preview_page_uses_editor_prefixed_assets_and_api() {
        let project = Project::default();
        let html = render_page(&project, &exported_state(), &WebRenderOptions::preview()).unwrap();
        assert!(html.contains("href=\"/web/tinyui_web.css\""));
        assert!(html.contains("src=\"/web/htmx.min.js\""));
        assert!(html.contains("data-tinyui-api=\"/web/api/tinyui\""));
        assert!(html.contains("hx-post=\"/web/api/tinyui/event\""));
    }

    #[test]
    fn fragment_marks_oob_and_applies_runtime_overrides() {
        let project = Project::default();
        let widget = &project.screens[0].widgets[0];
        let mut hidden = HashSet::new();
        hidden.insert(widget.id.clone());
        let mut disabled = HashSet::new();
        disabled.insert(widget.id.clone());
        let mut bg_overrides = HashMap::new();
        bg_overrides.insert(widget.id.clone(), "#112233".into());
        let packages: Vec<ExternalWidgetPackage> = Vec::new();
        let ctx = RenderState {
            hidden: &hidden,
            disabled: &disabled,
            bg_overrides: &bg_overrides,
            external_packages: &packages,
            active_screen: &project.screens[0].id,
            revision: 3,
        };
        let html =
            render_widget_fragment(widget, &ctx, &WebRenderOptions::exported(), true).unwrap();
        assert!(html.contains("hx-swap-oob=\"outerHTML\""));
        assert!(html.contains("hidden"));
        assert!(html.contains("tinyui-disabled"));
        assert!(html.contains("background-color:rgba(17, 34, 51, 0.0000)"));
    }

    #[test]
    fn renders_external_widget_from_preview_recipe_with_defaults_and_scaling() {
        let packages = crate::widgets::external::load_packages(Path::new("widgets")).unwrap();
        let package = packages
            .iter()
            .find(|item| item.manifest.id == "analog-gauge")
            .expect("example package is installed");
        let mut widget = WidgetRegistry::builtins()
            .default_widget("arc", "gauge_1")
            .unwrap();
        widget.kind = WidgetKind::External("analog-gauge".into());
        widget.width = 180;
        widget.height = 90;
        widget.custom_properties.clear();
        widget
            .custom_properties
            .insert("value".into(), Value::from(75));
        let ctx = RenderState {
            hidden: &HashSet::new(),
            disabled: &HashSet::new(),
            bg_overrides: &HashMap::new(),
            external_packages: &packages,
            active_screen: "main",
            revision: 1,
        };
        let html =
            render_widget_fragment(&widget, &ctx, &WebRenderOptions::exported(), false).unwrap();
        assert!(html.contains("tinyui-widget-external"));
        assert!(html.contains("viewBox=\"0 0 120 120\""));
        assert!(html.contains("width=\"180\" height=\"90\""));
        assert!(html.contains("fill=\"#f4f4f5\""));
        assert!(html.contains("stroke=\"#2563eb\""));
        assert!(html.contains("role=\"img\""));
        assert!(package.manifest.default_size.width == 120);
    }

    #[test]
    fn normalizes_runtime_color_arguments() {
        assert_eq!(normalize_color_arg("#A1B2C3").as_deref(), Some("#a1b2c3"));
        assert_eq!(normalize_color_arg("0x0a0B0c").as_deref(), Some("#0a0b0c"));
        assert_eq!(normalize_color_arg("0x1").as_deref(), Some("#000001"));
        assert_eq!(normalize_color_arg("4276803").as_deref(), Some("#414243"));
        assert_eq!(normalize_color_arg("a1b2c3").as_deref(), Some("#a1b2c3"));
        assert_eq!(normalize_color_arg("#a1b2c3ff"), None);
        assert_eq!(normalize_color_arg("0xzzzzzz"), None);
        assert_eq!(normalize_color_arg("0x1000000"), None);
        assert_eq!(normalize_color_arg("#12345"), None);
        assert_eq!(normalize_color_arg("rgb(1,2,3)"), None);
    }

    #[test]
    fn escapes_html_attributes_and_text() {
        assert_eq!(
            escape_html("a&b<c>\"d\"'e'\0"),
            "a&amp;b&lt;c&gt;&quot;d&quot;&#39;e&#39;&#0;"
        );
        assert_eq!(css_rgba("#ff8000", 128), "rgba(255, 128, 0, 0.5020)");
        assert_eq!(css_rgba("invalid", 255), "rgba(0, 0, 0, 1.0000)");
    }
}
