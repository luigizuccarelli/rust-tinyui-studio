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

Click **Generate C + Web** to write `tinyui_ui.c` and `tinyui_ui.h` directly
into the configured export directory (alongside the web target files described
below). The generated C files use LVGL's public API and do not depend on TinyUI
Studio at runtime. Add both files to your LVGL application and call
`tinyui_ui_init()` after `lv_init()` and display initialization.

The generator supports labels, buttons, sliders, switches, bars and multiple screens. The
application remains responsible for display, input-device and platform
initialization. Target API: LVGL 9.x (initially intended for 9.2+).

The default export path is `../lvgl-generated-code/output`, relative to the
working directory from which TinyUI Studio is launched. Absolute paths are also
accepted. TinyUI Studio writes the two LVGL UI files and the web target bundle;
it does not modify `main.c`, `Makefile` or `lv_conf.h`.

## Web target (HTML + htmx + Rust)

TinyUI Studio v0.21.0 adds a web target generated from the same project JSON.
The Rust backend renders the current UI state as HTML and returns widget HTML
fragments for events. The browser uses a vendored copy of htmx 2.0.4 (plus a
small vanilla JavaScript controller for continuous controls), so the generated
web target does not load CDN scripts or external CSS and works offline.

Supported widgets: labels, buttons, sliders, switches, bars, arcs, Font Awesome
icons, containers and declarative external widgets (rendered from their SVG
preview recipe).

### New project workflow: design, generate, then view

Design mode and the web viewer are separate modes, and the viewer renders the
web target from project JSON rather than from the generated LVGL C code:

1. Start the editor in design mode (no arguments) and create your project:
   ```sh
   cargo run
   ```
   The editor runs at `http://0.0.0.0:3000`. Use **Web preview** while designing
   if you want an in-editor preview of the current saved project.
2. Click **Generate C + Web**. The default export directory is
   `../lvgl-generated-code/output` (relative to the working directory you
   launched TinyUI Studio from). This writes `tinyui_ui.c` and `tinyui_ui.h` for
   your LVGL firmware, plus the six web target files listed below.
3. View the completed design through the web runtime with the `--web` flag:
   ```sh
   cargo run -- --web --dir ../lvgl-generated-code/output
   ```
   The server reads `tinyui_web_state.json` and the CSS/JS/font/htmx assets from
   that export directory (falling back to embedded assets if a file is missing)
   and serves the page on `http://0.0.0.0:8080`. You can also point it directly
   at a project JSON file with `--web --project <file>`.

The generated C files are for the LVGL firmware target and are not parsed or
converted by `--web`; both targets are generated independently from the same
project JSON. `tinyui_ui.html` is the initial page shell, not a fully standalone
static app: htmx interactions and dynamic updates require the Rust `--web`
server to be running.

### Generate C + Web

Click **Generate C + Web** in the editor to write the normal LVGL C output plus
the web target into the configured export directory:

- `tinyui_ui.c` and `tinyui_ui.h` — unchanged LVGL 9 C target
- `tinyui_ui.html` — page shell and initial widget markup
- `tinyui_web.css` — widget styling and embedded-font declaration
- `tinyui_web.js` — slider/switch/arc interaction and htmx event wiring
- `htmx.min.js` — vendored htmx 2.0.4
- `tinyui_fontawesome.woff2` — icon font used by icon widgets
- `tinyui_web_state.json` — project JSON used to start the Rust web server

The exported files are self-contained for same-origin hosting. The Rust server
can render from the state file and serve edited CSS/JS from the same directory.

### Editor preview

Click **Web preview** in the editor. The editor saves the current project and
opens `/web` in a new tab. Preview assets are served from `/web/...` and the
preview API from `/web/api/tinyui/...`; opening the preview starts a fresh web
session for the saved project.

### Standalone web server

```sh
cargo run --release -- --web --project projects/hello-display.json --port 8080
```

Or serve an exported directory (assets are read from that directory when
present, otherwise the embedded copies are used):

```sh
cargo run --release -- --web --dir ../lvgl-generated-code/output --host 0.0.0.0 --port 8080
```

Options (the `--web` flag must be the first argument):

| Option | Description |
| --- | --- |
| `--project <file>` | Project JSON to render. Defaults to `projects/hello-display.json` if present, otherwise the built-in project. |
| `--dir <directory>` | Read `tinyui_web_state.json` and assets from an exported directory. Cannot be combined with `--project`. |
| `--host <address>` | Bind address, default `0.0.0.0`. |
| `--port <port>` | Bind port, default `8080`. |
| `--webhook <url>` | Forward display events to a cloud endpoint as JSON. |

### Widget and display events

| Widget | Browser interaction | Server event | Transport |
| --- | --- | --- | --- |
| Button | click | `clicked` | htmx `hx-post` + `hx-vals` |
| Slider | drag or change | `value_changed` with `value` | htmx `htmx.ajax` |
| Switch | toggle | `value_changed` with `checked` | htmx `htmx.ajax` |
| Arc | pointer drag or arrow/Home/End keys | `value_changed` with `value` | htmx `htmx.ajax` |
| Label, Bar, Icon, Container, External | no display event | — | runtime setter API / webhook updates |

Events are accepted as URL-encoded forms (used by htmx) or JSON. The event
endpoint returns the updated widget HTML as the primary response and adds
`hx-swap-oob="outerHTML"` fragments for any other widgets changed by a webhook.
Replies include `X-TinyUI-Revision` and `Cache-Control: no-store`.

Each widget also dispatches a bubbling `tinyui:event` browser `CustomEvent`
from its root element for client-side integrations. Its `detail` contains
`widgetId`, `widgetType`, `event` and event-specific fields such as `value` or
`checked`. Continuous controls emit local `input` events while dragging and
send `value_changed` to the backend when the value settles.

### HTTP API

All routes are relative to the standalone root; the editor preview uses the same
handlers under `/web/api/tinyui`.

| Method and route | Purpose |
| --- | --- |
| `GET /` | Render the full web target page. |
| `GET /healthz` | Health check, returns `ok`. |
| `GET /tinyui_web.css`, `/tinyui_web.js`, `/htmx.min.js`, `/tinyui_fontawesome.woff2` | Embedded or exported assets. |
| `POST /api/tinyui/event` | Submit a display event. |
| `POST /api/tinyui/set/{symbol}` | Call a runtime setter by generated C symbol name. |
| `GET /api/tinyui/widgets/{widget_id}` | Render one widget's current HTML fragment. |
| `GET /api/tinyui/state` | Current session state, project and revision as JSON. |
| `GET /api/tinyui/events?since=<revision>` | Recent event log as JSON. |
| `POST /api/tinyui/screen` | Switch active screen (`screen=<id>`). |

Event request examples:

```sh
curl -X POST http://127.0.0.1:8080/api/tinyui/event \
  -H 'Content-Type: application/json' \
  -d '{"widget":"button_1","event":"clicked"}'

curl -X POST http://127.0.0.1:8080/api/tinyui/event \
  -d 'widget=brightness&event=value_changed&value=75'
```

`event` accepts `clicked` (alias `click`) for buttons and `value_changed`
(alias `change`) for switches, sliders and arcs. Slider/arc values are clamped
to the widget range. Unknown, hidden, disabled or incompatible widget events
return `400 Bad Request` without changing session state.

Runtime setters mirror the C header declarations generated as
`tinyui_set_<widget>_<property>`:

- Every widget: `bg_color`, `visible`, `position` (requires `x` and `y`), `enabled`
- Label and button: `text`, `text_color`
- Icon: `icon_color`
- Switch: `checked`
- Slider, bar and arc: `value`

Setter arguments can be form fields or JSON fields. Text uses `text` or
`value`; colors use `color_hex`, `color` or `value`; booleans use `checked`,
`visible`, `enabled` or `value` and accept `true/false`, `1/0`, `yes/no`,
`on/off`. Colors accept `#rrggbb`, `0xrrggbb`, six hex digits or a decimal
integer, matching the C runtime setter color format.

```sh
curl -X POST http://127.0.0.1:8080/api/tinyui/set/tinyui_set_label_1_text \
  -d 'text=Updated from the backend'

curl -X POST http://127.0.0.1:8080/api/tinyui/set/tinyui_set_brightness_value \
  -H 'Content-Type: application/json' -d '{"value":80}'
```

### Cloud webhook integration

With `--webhook <url>`, every display event is forwarded as JSON after the local
state update:

```json
{
  "revision": 1,
  "event": "clicked",
  "handler": "ui_event_pressed",
  "widget_id": "button_1",
  "widget_type": "button",
  "screen_id": "main",
  "value": 50,
  "checked": false,
  "text": "Press me",
  "x": 24,
  "y": 88,
  "width": 150,
  "height": 52,
  "timestamp_secs": 1760000000
}
```

A successful `2xx` response may be empty, `{}`, or return widget updates which
are applied before the response fragments are rendered:

```json
{
  "updates": [
    { "widget": "label_1", "text": "Updated by cloud", "bg_color": "#112233" },
    { "widget": "wifi", "checked": true, "visible": true, "enabled": true }
  ]
}
```

An update may set `value`, `checked`, `text`, `color`, `text_color`,
`bg_color`, `visible`, `enabled`, `x` or `y`. `text_color` maps to the widget's
text color (for a label it updates the font color, matching the runtime setter),
and `bg_color` updates the style override. Invalid update entries are logged
and skipped; HTTP or JSON errors in the webhook are logged and do not fail the
display event. Set `TINYUI_WEBHOOK_TIMEOUT_MS` to change the default 2500 ms
timeout. Events are not forwarded for runtime setter API calls.

### Hosting on cloud infrastructure

- Build with `cargo build --release`; the web assets, vendored htmx and icon font
  are embedded in the binary. Serve static assets from the binary or from the
  exported directory with `--dir`.
- Bind `0.0.0.0` (the default for `--web`) and attach TLS/authentication at a
  reverse proxy or platform ingress. The API has no built-in authentication.
- For a container, use an entry point such as:
  `rust-tinyui-studio --web --dir /app/output --host 0.0.0.0 --port 8080`
  (or pass the platform's `PORT` value to `--port`).
- Web session state is in memory. Restarting the process resets widget values;
  run one replica or use sticky sessions when scaling horizontally. State is
  seeded from the project or exported `tinyui_web_state.json`.
- External widgets load from the `widgets/` directory in the process working
  directory; include it in the deployment when the project uses external
  widget packages.
- Same-origin hosting (the bundled page and API behind one host, or a reverse
  proxy under `/api/tinyui`) is recommended. If the static bundle is hosted on
  a separate origin/domain, set `data-tinyui-api` in `tinyui_ui.html` to the
  backend API URL (for example `https://api.example.com/api/tinyui`), or define
  `window.TINYUI_API_BASE` before loading `tinyui_web.js`, and configure CORS on
  the backend or an API proxy.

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
