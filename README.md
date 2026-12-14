# TinyUI Studio

A lightweight browser-based visual editor for embedded LVGL interfaces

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
