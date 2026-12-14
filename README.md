# TinyUI Studio


### Example application updates

```c
#include "tinyui_ui.h"

void update_dashboard(void)
{
    tinyui_set_temperature_text("26.5 C");\n    tinyui_set_temperature_text_color(0x00FF00);
    tinyui_set_wifi_checked(true);
    tinyui_set_brightness_value(75);
    tinyui_set_battery_value(82);
    tinyui_set_temperature_bg_color(0x102030);
    tinyui_set_temperature_visible(true);
    tinyui_set_temperature_position(12, 24);
    tinyui_set_temperature_enabled(false);
}
```

The generated header contains one setter per supported widget, named from its project widget ID (for example `tinyui_set_label_1_text`). Call runtime setters from the LVGL thread/task. If sensor data arrives in another FreeRTOS task, pass the update to the LVGL task using your application's queue or synchronization mechanism; do not call LVGL APIs concurrently from arbitrary tasks.

## v0.12.0 — Named application callbacks

- Added an Events section to the inspector for Button, Switch and Slider widgets.
- Assign an optional application callback name to each interactive widget.
- Generated `tinyui_ui.h` declares the application functions for the user to implement.
- Generated `tinyui_ui.c` attaches LVGL event callbacks and forwards click, switch state and slider value.
- Callback signatures are simple and explicit: `void handler(void)`, `void handler(bool enabled)`, and `void handler(int32_t value)`.
- Callback names are validated as C identifiers; conflicting signatures are rejected.
- No application event framework or hardware-specific code is generated.

### Application callback signatures

| Widget | LVGL event | Application callback |
|---|---|---|
| Button | `LV_EVENT_CLICKED` | `void ui_event_name(void)` |
| Switch | `LV_EVENT_VALUE_CHANGED` | `void ui_event_name(bool enabled)` |
| Slider | `LV_EVENT_VALUE_CHANGED` | `void ui_event_name(int32_t value)` |

Implement the declared functions in your application code. Keep hardware operations in the application layer; callbacks execute in the LVGL event context.

## v0.11.0 — Declarative external widgets in the editor

- Discovered external packages appear in the toolbox.
- External widgets can be added to the canvas using manifest default dimensions and property defaults.
- Manifest-defined string, number, boolean and color properties are editable in the inspector.
- `svg-primitives-v1` preview recipes support circle, line and rectangle primitives with literal attributes or `${properties.name}` bindings.
- `lvgl-recipe-v1` generation supports a deliberately small allow-list of LVGL object constructors and setter functions.
- External widget instances retain their custom properties in the v2 project JSON.
- Packages remain data-only. No scripts, arbitrary C fragments, dynamic Rust or runtime plugin dependencies are loaded.

**Recipe limits:** preview primitives are `circle`, `line`, and `rect`. The LVGL generator currently allows `lv_arc_create` and the `lv_arc_set_range` / `lv_arc_set_value` setters. Unsupported operations fail with a clear error.


## v0.10.0 — First additional built-in widgets

- Added Slider, Switch, and Bar as built-in Rust widget modules.
- Registered all five built-ins (Label, Button, Slider, Switch, Bar) in the central widget registry.
- Added toolbox entries, basic SVG previews, and inspector controls for numeric range/value.
- Added LVGL 9 code generation using `lv_slider_create`, `lv_switch_create`, and `lv_bar_create`.
- Extended v2 widget properties with `value`, `min_value`, `max_value`, and `checked`; old projects receive safe defaults.
- Kept the external package loader as discovery/validation only; declarative external packages are not yet instantiated or generated.


A deliberately small browser-based visual editor for embedded interfaces.

## v0.9.0 — Declarative external widget package discovery

- Added a small loader for packages under `widgets/<package-id>/`.
- Each package supplies `manifest.json`, `preview.json`, and `generator.json`.
- Manifests describe identity, category, default size, and simple property definitions.
- Preview and generator recipes are parsed as JSON data only. No package code is loaded or executed.
- Added `GET /api/external-widgets` to return discovered package definitions.
- Added an `analog-gauge` example package.
- Invalid manifests, recipes, IDs, dimensions, and property types return a clear error.
- Built-in Label and Button behavior and the existing editor/export workflow remain unchanged.

**v0.9 is package discovery and validation, not yet full toolbox integration.** External
widgets are not yet editable on the canvas or emitted by the LVGL generator. That
will require the next step: preserving arbitrary widget types/properties in the
project model and safely interpreting the limited preview/generator recipe formats.

## Previous release (v0.8.0) — Hybrid preview and generator dispatch

- Split the SVG preview into widget-specific Label and Button renderers.
- Kept selection outlines, resize handles, layers, and editor interactions in the canvas controller.
- Added a registry-level `generate_widget` dispatch method so the generator assembler no longer reaches into plugin implementations directly.
- Kept each widget's LVGL C implementation in its Rust module.
- Preserved the v2 JSON project format, existing styling controls, export path, and generated file names.
- No new widget types or runtime dependencies added.

The SVG preview is a lightweight editor representation, not a pixel-perfect LVGL renderer.

## Requirements

- Rust stable toolchain (`rustup`, `cargo`)
- A modern browser

## Run

```sh
cargo run
```

Open <http://127.0.0.1:3000>.

The app creates `projects/hello-display.json` when you save. The initial project is
provided by the Rust model default.

## Development

```sh
cargo check
cargo fmt
cargo clippy -- -D warnings
cargo test
```

## Existing editor workflow

TinyUI Studio remains a local Axum server with HTML, CSS and vanilla JavaScript.
The SVG canvas is an editor representation, not a pixel-accurate LVGL renderer.
The JSON project remains the source of truth. The server binds to `127.0.0.1`.

The current editor supports labels, buttons, sliders, switches and bars, selection, dragging, resizing,
multiple selection, alignment, distribution, copy/paste, undo/redo, grid snapping,
and styling controls.

## LVGL 9 C code generation

Click **Generate C** to write `tinyui_ui.c` and `tinyui_ui.h` directly into the
configured export directory. The generated files use LVGL's public API and do not
depend on TinyUI Studio at runtime. Add both files to your LVGL application and
call `tinyui_ui_init()` after `lv_init()` and display initialization.

The generator supports labels, buttons, sliders, switches, bars and multiple screens. The
application remains responsible for display, input-device and platform
initialization. Target API: LVGL 9.x (initially intended for 9.2+).

The default export path is `../lvgl-generated-code/output`, relative to the
working directory from which TinyUI Studio is launched. Absolute paths are also
accepted. Only the two generated UI files are written; TinyUI Studio does not
modify `main.c`, `Makefile` or `lv_conf.h`.

## Widget architecture direction

- Built-in widgets are Rust modules registered centrally.
- External widgets use constrained declarative packages, not dynamically loaded Rust or arbitrary executable code.
- Widget-specific settings and shared appearance settings will be separated in
  a future versioned project model.
- SVG preview and LVGL generation will be dispatched through widget definitions
  as the architecture evolves.
- Generated output remains ordinary LVGL C, with no TinyUI Studio runtime.

In v0.8, the browser canvas delegates widget appearance to dedicated preview renderers, while the registry provides the single dispatch point for widget validation and LVGL generation. The core canvas still owns selection and resize affordances.


## Makefile shortcuts

Run `make` to show the available commands. Common commands:

- `make run` — start TinyUI Studio
- `make fmt` — format Rust source
- `make check` — run `cargo check`
- `make test` — run `cargo test`
- `make build` — build the debug binary
- `make release` — build the optimized binary
- `make verify` — check formatting, compile, and run tests
- `make clean` — remove Cargo build artifacts

The Makefile is a thin wrapper around Cargo; Cargo remains the actual build system.


## v0.7.1 project format

Projects are now saved as format version 2. Widget geometry is stored under
`geometry`, shared visual settings under `appearance`, and widget-specific
settings under `properties`. Existing flat v1 widget objects are accepted and
migrated when loaded/saved. The editor keeps a compact internal representation
and writes the versioned JSON structure at the API boundary.


## External widget packages (v0.9)

Create one folder per package under `widgets/`:

```text
widgets/
└── analog-gauge/
    ├── manifest.json
    ├── preview.json
    └── generator.json
```

`manifest.json` requires `id`, `name`, `version`, and `category`. Optional fields
include `description`, `default_size` (`width`, `height`), and `properties`. Supported
property types are `string`, `number`, `boolean`, and `color`. Package IDs may contain
lowercase ASCII letters, digits, hyphens, and underscores.

`preview.json` and `generator.json` must currently be JSON objects. They are loaded
and returned as declarative data; v0.9 does not interpret their instructions.
Inspect discovered packages at `http://127.0.0.1:3000/api/external-widgets`.

### Example application implementation

If the inspector callback is set to `ui_event_power_pressed`, TinyUI Studio declares it in `tinyui_ui.h`. Implement it in your own application source:

```c
#include "tinyui_ui.h"

void ui_event_power_pressed(void)
{
    /* Application-owned hardware action goes here. */
    // gpio_set_level(LED_GPIO, 1);
}
```

For a switch callback named `ui_event_wifi_changed`, the generated declaration is:

```c
void ui_event_wifi_changed(bool enabled);
```

For a slider callback named `ui_event_brightness_changed`:

```c
void ui_event_brightness_changed(int32_t value);
```

Include `tinyui_ui.h` from the application source so the compiler checks the callback signatures.

## EEZ Studio LVGL widget importer (v0.15)

Use **Import EEZ LVGL** to select an EEZ Studio `.eez-project` JSON file. The
importer reads individual widget nodes from the project tree; it does not import
EEZ Flow, project logic, generated C, screens, or application code. Imported
widgets are added to the currently selected TinyUI screen.

Initial mappings: `LVGLLabelWidget` → Label, `LVGLButtonWidget` → Button,
`LVGLSliderWidget` → Slider, `LVGLSwitchWidget` → Switch,
`LVGLBarWidget` → Bar, and `LVGLArcWidget` → the bundled `eez-lvgl-arc`
external widget recipe. Geometry and basic literal content/range values are
mapped. Unsupported widget types are skipped and reported. EEZ styles, dynamic
expressions, and event handlers are not reproduced; the import report calls out
these approximations. The importer never executes content from the source file.

A small fixture is included at `examples/eez-lvgl-widget-import.json` for testing
without installing EEZ Studio.
