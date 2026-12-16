const FONT_AWESOME_ICONS = {"home":61461,"heart":61444,"wifi":61931,"battery-full":62016,"thermometer-half":62153,"cog":61459,"bell":61683,"check":61452,"times":61453,"arrow-up":61538,"arrow-down":61539,"plus":61543,"minus":61544,"user":61447,"cloud":61634,"lock":61475,"unlock":61596,"play":61515,"pause":61516,"stop":61517,"refresh":61473,"exclamation-triangle":61553,"power-off":61457,"bluetooth":62099,"signal":61458,"tachometer":61668,"lightbulb-o":61675};
const svgNS = "http://www.w3.org/2000/svg";
const canvas = document.querySelector("#canvas");
const layer = document.querySelector("#widget-layer");
const form = document.querySelector("#properties-form");
const emptyInspector = document.querySelector("#empty-inspector");
const multiInspector = document.querySelector("#multi-inspector");
const history = [];
const future = [];
const HISTORY_LIMIT = 100;

const fields = {
  text: document.querySelector("#prop-text"),
  x: document.querySelector("#prop-x"),
  y: document.querySelector("#prop-y"),
  width: document.querySelector("#prop-width"),
  height: document.querySelector("#prop-height"),
  color: document.querySelector("#prop-color"),
  text_color: document.querySelector("#prop-text-color"),
  font_size: document.querySelector("#prop-font-size"),
  text_align: document.querySelector("#prop-text-align"),
  padding: document.querySelector("#prop-padding"),
  radius: document.querySelector("#prop-radius"),
  border_width: document.querySelector("#prop-border-width"),
  border_color: document.querySelector("#prop-border-color"),
  bg_opacity: document.querySelector("#prop-bg-opacity"),
  text_opacity: document.querySelector("#prop-text-opacity"),
  event_handler: document.querySelector("#prop-event-handler"),
  value: document.querySelector("#prop-value"), min_value: document.querySelector("#prop-min-value"), max_value: document.querySelector("#prop-max-value"), checked: document.querySelector("#prop-checked"),
  start_angle: document.querySelector("#prop-start-angle"), end_angle: document.querySelector("#prop-end-angle"), rotation: document.querySelector("#prop-rotation")
};

let project = null;
let selectedIds = new Set();
let gesture = null;
let editTimer = null;
let internalClipboard = [];
let externalPackages = [];

function currentScreen() { return project.screens[0]; }

function normalizeProject(data) {
  data.format_version = 2;
  data.display = data.display || { width: 480, height: 320 };
  data.display.width = Number(data.display.width) || 480;
  data.display.height = Number(data.display.height) || 320;
  for (const screen of data.screens || []) {
    screen.widgets = (screen.widgets || []).map(widget => {
      const geometry = widget.geometry || widget;
      const appearance = widget.appearance || widget;
      const properties = widget.properties || widget;
      return {
        id: widget.id, type: widget.type,
        event_handler: widget.events?.handler ?? widget.event_handler ?? "",
        x: geometry.x ?? 0, y: geometry.y ?? 0,
        width: geometry.width ?? 100, height: geometry.height ?? 32,
        custom_properties: ["label","button","slider","switch","bar","arc","container","icon"].includes(widget.type)
          ? Object.fromEntries(Object.entries(properties).filter(([key]) => !["text","value","min_value","max_value","checked"].includes(key)))
          : { ...properties },
        text: properties.text ?? "", value: properties.value ?? 50, min_value: properties.min_value ?? 0, max_value: properties.max_value ?? 100, checked: properties.checked ?? false,
        color: appearance.color ?? (widget.type === "button" ? "#2563eb" : "#f4f4f5"),
        text_color: appearance.text_color ?? "#ffffff",
        font_size: appearance.font_size ?? 0,
        text_align: appearance.text_align ?? (widget.type === "button" ? "center" : "left"),
        padding: appearance.padding ?? 0,
        radius: appearance.radius ?? (widget.type === "button" ? 7 : 0),
        border_width: appearance.border_width ?? 0,
        border_color: appearance.border_color ?? "#000000",
        bg_opacity: appearance.bg_opacity ?? (widget.type === "button" ? 255 : 0),
        text_opacity: appearance.text_opacity ?? 255
      };
    });
  }
  return data;
}
function serializeProject(data) {
  return {
    format_version: 2,
    name: data.name,
    target: data.target,
    display: data.display,
    screens: data.screens.map(screen => ({
      id: screen.id, name: screen.name,
      widgets: screen.widgets.map(widget => ({
        id: widget.id, type: widget.type,
        geometry: { x: widget.x, y: widget.y, width: widget.width, height: widget.height },
        appearance: {
          color: widget.color, text_color: widget.text_color, font_size: widget.font_size,
          text_align: widget.text_align, padding: widget.padding, radius: widget.radius,
          border_width: widget.border_width, border_color: widget.border_color,
          bg_opacity: widget.bg_opacity, text_opacity: widget.text_opacity
        },
        properties: ["label","button","slider","switch","bar","arc","container","icon"].includes(widget.type)
          ? { ...widget.custom_properties, text: widget.text, value: widget.value, min_value: widget.min_value, max_value: widget.max_value, checked: widget.checked }
          : { ...widget.custom_properties },
        events: { handler: widget.event_handler || "" }
      }))
    }))
  };
}
function selectedWidgets() {
  return currentScreen().widgets.filter(widget => selectedIds.has(widget.id));
}
function selectedWidget() {
  const widgets = selectedWidgets();
  return widgets.length === 1 ? widgets[0] : null;
}
// Status feedback is handled by toast notifications in v0.7.
function setStatus(_message, _error = false) {}

let toastTimer = null;
function showToast(message, error = false) {
  const toast = document.querySelector("#toast");
  if (!toast) return;
  window.clearTimeout(toastTimer);
  toast.textContent = message;
  toast.classList.toggle("error", error);
  toast.hidden = false;
  toastTimer = window.setTimeout(() => {
    toast.hidden = true;
  }, error ? 5000 : 3200);
}
function snapshot() { return JSON.stringify(project); }
function recordState() {
  const state = snapshot();
  if (history.at(-1) !== state) {
    history.push(state);
    if (history.length > HISTORY_LIMIT) history.shift();
    future.length = 0;
    updateHistoryButtons();
  }
}
function updateHistoryButtons() {
  document.querySelector("#undo-button").disabled = history.length <= 1;
  document.querySelector("#redo-button").disabled = future.length === 0;
}
function restore(state) {
  project = JSON.parse(state);
  selectedIds = new Set([...selectedIds].filter(id =>
    currentScreen().widgets.some(widget => widget.id === id)));
  render();
  updateHistoryButtons();
}
function undo() {
  if (history.length <= 1) return;
  future.push(history.pop());
  restore(history.at(-1));
  setStatus("Undo");
}
function redo() {
  if (!future.length) return;
  const state = future.pop();
  history.push(state);
  restore(state);
  setStatus("Redo");
}
function makeSvg(tag, attrs = {}) {
  const node = document.createElementNS(svgNS, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  return node;
}
function addHandle(group, name, x, y) {
  const size = 7;
  group.append(makeSvg("rect", {
    class: `resize-handle handle-${name}`,
    "data-handle": name,
    x: x - size / 2, y: y - size / 2, width: size, height: size, rx: 1
  }));
}
function renderButtonPreview(group, widget) {

    group.append(makeSvg("rect", {
      class: "widget-button", width: widget.width, height: widget.height,
      fill: widget.color,
      "fill-opacity": (widget.bg_opacity ?? 255) / 255,
      stroke: widget.border_color || "#000000",
      "stroke-width": widget.border_width || 0,
      rx: widget.radius ?? 7
    }));
    const text = makeSvg("text", {
      class: "widget-button-text",
      x: widget.text_align === "left" ? (widget.padding || 0) : widget.text_align === "right" ? widget.width - (widget.padding || 0) : widget.width / 2,
      y: widget.height / 2,
      fill: widget.text_color || "#ffffff",
      "fill-opacity": (widget.text_opacity ?? 255) / 255,
      "text-anchor": widget.text_align === "left" ? "start" : widget.text_align === "right" ? "end" : "middle"
    });
    // Inline style wins over the generic preview CSS, so the selected size is visible.
    text.style.fontSize = `${widget.font_size || 16}px`;
    text.textContent = widget.text;
    group.append(text);
}

function renderLabelPreview(group, widget) {

    // Labels are transparent by default, but still render border/radius/background
    // when those properties are configured.
    group.append(makeSvg("rect", {
      class: "widget-label-background",
      width: widget.width, height: widget.height,
      fill: widget.text_color || "#000000",
      "fill-opacity": (widget.bg_opacity ?? 0) / 255,
      stroke: widget.border_color || "#000000",
      "stroke-width": widget.border_width || 0,
      rx: widget.radius || 0
    }));
    const text = makeSvg("text", {
      class: "widget-label",
      x: widget.text_align === "center" ? widget.width / 2 + (widget.padding || 0) / 2 :
         widget.text_align === "right" ? widget.width - (widget.padding || 0) : (widget.padding || 0),
      y: Math.min(widget.height / 2, 18),
      fill: widget.color,
      opacity: (widget.text_opacity ?? 255) / 255,
      "text-anchor": widget.text_align === "center" ? "middle" : widget.text_align === "right" ? "end" : "start"
    });
    // Inline style wins over the generic preview CSS, so the selected size is visible.
    text.style.fontSize = `${widget.font_size || 20}px`;
    text.style.fill = widget.color || "#f4f4f5";
    text.textContent = widget.text;
    group.append(text);
}

function recipeValue(value, widget) {
  if (typeof value !== "string") return value;
  const match = value.match(/^\$\{properties\.([a-zA-Z0-9_]+)\}$/);
  return match ? widget.custom_properties?.[match[1]] : value;
}
function renderExternalPreview(group, widget, pkg) {
  const preview = pkg.preview;
  if (preview.renderer !== "svg-primitives-v1" || !Array.isArray(preview.elements)) {
    throw new Error(`Unsupported preview recipe for ${pkg.manifest.name}`);
  }
  for (const element of preview.elements) {
    const shape = element.shape;
    if (!["circle","line","rect"].includes(shape)) throw new Error(`Unsupported SVG primitive: ${shape}`);
    const attrs = {};
    for (const [key, raw] of Object.entries(element)) {
      if (key === "shape") continue;
      const value = recipeValue(raw, widget);
      const allowed = ["cx","cy","r","x","y","x1","y1","x2","y2","width","height","rx","fill","stroke","stroke_width","opacity"];
      if (!allowed.includes(key)) throw new Error(`Unsupported preview attribute: ${key}`);
      attrs[key === "stroke_width" ? "stroke-width" : key] = value;
    }
    group.append(makeSvg(shape, attrs));
  }
}
function renderExternalToolbox() {
  const section = document.querySelector("#external-widget-list");
  section.replaceChildren();
  for (const pkg of externalPackages) {
    const button = document.createElement("button");
    button.className = "tool-item";
    button.type = "button";
    button.dataset.externalAdd = pkg.manifest.id;
    const icon = document.createElement("span"); icon.className = "tool-icon"; icon.textContent = "◇";
    const label = document.createElement("span");
    const name = document.createElement("b"); name.textContent = pkg.manifest.name;
    const small = document.createElement("small"); small.textContent = pkg.manifest.category;
    label.append(name, small);
    const plus = document.createElement("span"); plus.className = "plus"; plus.textContent = "+";
    button.append(icon, label, plus);
    button.addEventListener("click", () => addExternalWidget(pkg));
    section.append(button);
  }
}
function renderExternalInspector(widget) {
  const host = document.querySelector("#external-properties");
  host.replaceChildren();
  const pkg = externalPackages.find(item => item.manifest.id === widget.type);
  if (!pkg) return;
  for (const definition of pkg.manifest.properties || []) {
    const field = document.createElement("div"); field.className = "field";
    const label = document.createElement("label"); label.textContent = definition.label || definition.name;
    label.htmlFor = `external-${definition.name}`;
    let input;
    if (definition.type === "boolean") {
      input = document.createElement("select");
      for (const [value,text] of [["false","Off"],["true","On"]]) {
        const option=document.createElement("option"); option.value=value; option.textContent=text; input.append(option);
      }
    } else {
      input = document.createElement("input");
      input.type = definition.type === "color" ? "color" : definition.type === "number" ? "number" : "text";
    }
    input.id = `external-${definition.name}`;
    input.dataset.externalProperty = definition.name;
    const value = widget.custom_properties?.[definition.name] ?? definition.default ?? "";
    input.value = String(value);
    field.append(label,input); host.append(field);
  }
}
function addExternalWidget(pkg) {
  const props = {};
  for (const definition of pkg.manifest.properties || []) props[definition.name] = definition.default ?? null;
  const count = currentScreen().widgets.length + 1;
  const widget = {
    id: `${pkg.manifest.id}_${crypto.randomUUID().slice(0,8)}`, type: pkg.manifest.id,
    x: 30 + (count % 5) * 15, y: 30 + (count % 5) * 15,
    width: pkg.manifest.default_size.width, height: pkg.manifest.default_size.height,
    text: pkg.manifest.name, color: "#2563eb", text_color: "#ffffff", font_size: 0,
    text_align: "center", padding: 0, radius: 0, border_width: 0, border_color: "#000000",
    bg_opacity: 0, text_opacity: 255, value: 0, min_value: 0, max_value: 100,
    checked: false, custom_properties: props
  };
  currentScreen().widgets.push(widget); selectedIds = new Set([widget.id]);
  recordState(); render(); setStatus("External widget added");
}
function renderWidgetPreview(group, widget) {
  const renderers = { icon: (g,w) => {
      const codepoint = FONT_AWESOME_ICONS[w.custom_properties?.icon_name || "home"] || FONT_AWESOME_ICONS.home;
      const glyph = makeSvg("text", {x:w.width/2, y:w.height/2, "text-anchor":"middle", "dominant-baseline":"central",
        fill:w.color, "font-family":"TinyUI FontAwesome, sans-serif", "font-size":Math.max(12,Math.min(w.width,w.height)*0.82)});
      glyph.textContent = String.fromCodePoint(codepoint);
      g.append(glyph);
    }, arc: (g,w) => {
      const cx=w.width/2, cy=w.height/2, radius=Math.max(8,Math.min(w.width,w.height)/2-12), circumference=2*Math.PI*radius;
      const ratio=w.max_value<=w.min_value?0:Math.max(0,Math.min(1,(w.value-w.min_value)/(w.max_value-w.min_value)));
      const start=Number(w.custom_properties?.start_angle??135), end=Number(w.custom_properties?.end_angle??45), rotation=Number(w.custom_properties?.rotation??0);
      const span=((end-start+360)%360)||360, progress=ratio*span/360*circumference;
      g.append(makeSvg("circle",{cx,cy,r:radius,fill:"none",stroke:"#d4d4d8","stroke-width":10,"stroke-dasharray":`${span/360*circumference} ${circumference}`,transform:`rotate(${start+rotation} ${cx} ${cy})`}));
      g.append(makeSvg("circle",{cx,cy,r:radius,fill:"none",stroke:w.color,"stroke-width":10,"stroke-linecap":"round","stroke-dasharray":`${progress} ${circumference}`,transform:`rotate(${start+rotation} ${cx} ${cy})`}));
    }, container: (g,w) => { g.append(makeSvg("rect",{width:w.width,height:w.height,rx:w.radius,fill:w.color,opacity:w.bg_opacity/255,stroke:w.border_color,"stroke-width":w.border_width})); }, button: renderButtonPreview, label: renderLabelPreview,
    slider: (g,w) => { const ratio = w.max_value <= w.min_value ? 0 : Math.max(0, Math.min(1, (w.value-w.min_value)/(w.max_value-w.min_value))); g.append(makeSvg("rect",{width:w.width,height:8,y:(w.height-8)/2,rx:4,fill:"#d4d4d8"})); g.append(makeSvg("rect",{width:w.width*ratio,height:8,y:(w.height-8)/2,rx:4,fill:w.color})); g.append(makeSvg("circle",{cx:w.width*ratio,cy:w.height/2,r:9,fill:w.color,stroke:"#fff","stroke-width":2})); },
    bar: (g,w) => { const ratio = w.max_value <= w.min_value ? 0 : Math.max(0, Math.min(1, (w.value-w.min_value)/(w.max_value-w.min_value))); g.append(makeSvg("rect",{width:w.width,height:w.height,rx:4,fill:"#e4e4e7"})); g.append(makeSvg("rect",{width:w.width*ratio,height:w.height,rx:4,fill:w.color})); },
    switch: (g,w) => { g.append(makeSvg("rect",{width:w.width,height:w.height,rx:w.height/2,fill:w.checked?"#16a34a":"#a1a1aa"})); g.append(makeSvg("circle",{cx:w.checked?w.width-w.height/2:w.height/2,cy:w.height/2,r:w.height/2-3,fill:"#fff"})); }
  };
  const renderer = renderers[widget.type];
  if (renderer) { renderer(group, widget); return; }
  const pkg = externalPackages.find(item => item.manifest.id === widget.type);
  if (!pkg) throw new Error(`Widget package is not installed: ${widget.type}`);
  renderExternalPreview(group, widget, pkg);
}

function updateDisplayCanvas() {
  const width = project.display.width;
  const height = project.display.height;
  canvas.setAttribute("viewBox", `0 0 ${width} ${height}`);
  canvas.setAttribute("aria-label", `${width} by ${height} design canvas`);
  canvas.querySelector(".screen-background").setAttribute("width", width);
  canvas.querySelector(".screen-background").setAttribute("height", height);
  canvas.querySelector(".grid-overlay").setAttribute("width", width);
  canvas.querySelector(".grid-overlay").setAttribute("height", height);
  document.querySelector("#display-width").value = width;
  document.querySelector("#display-height").value = height;
  document.querySelector("#display-size-label").textContent = `${width} × ${height}`;
}
function renderCanvas() {
  updateDisplayCanvas();
  layer.replaceChildren();
  for (const widget of currentScreen().widgets) {
    const isSelected = selectedIds.has(widget.id);
    const group = makeSvg("g", {
      class: `widget${isSelected ? " selected" : ""}`,
      transform: `translate(${widget.x} ${widget.y})`,
      "data-id": widget.id
    });
    renderWidgetPreview(group, widget);
    if (isSelected) {
      group.append(makeSvg("rect", {
        class: "selection", x: -3, y: -3,
        width: widget.width + 6, height: widget.height + 6
      }));
      // Resize handles are only shown for a single selected widget.
      if (selectedIds.size === 1) {
        const midX = widget.width / 2, midY = widget.height / 2;
        [
          ["nw", 0, 0], ["n", midX, 0], ["ne", widget.width, 0],
          ["e", widget.width, midY], ["se", widget.width, widget.height],
          ["s", midX, widget.height], ["sw", 0, widget.height], ["w", 0, midY]
        ].forEach(([name, x, y]) => addHandle(group, name, x, y));
      }
    }
    layer.append(group);
  }
  document.querySelector("#widget-count").textContent =
    `${currentScreen().widgets.length} widget${currentScreen().widgets.length === 1 ? "" : "s"}`;
}
function render() {
  const projectNameInput = document.querySelector("#project-name");
  if (projectNameInput && project) {
    if (projectNameInput.value !== project.name) projectNameInput.value = project.name;
    document.title = project.name ? `${project.name} — TinyUI Studio` : "TinyUI Studio";
  }
  renderCanvas();
  renderLayers();
  updateInspector();
  updateAlignmentButtons();
}
function renderLayers() {
  const list = document.querySelector("#layers-list");
  list.replaceChildren();
  const widgets = currentScreen().widgets;
  document.querySelector("#layer-count").textContent = widgets.length;
  [...widgets].reverse().forEach(widget => {
    const button = document.createElement("button");
    button.className = `layer-item${selectedIds.has(widget.id) ? " selected" : ""}`;
    button.type = "button";
    const symbol = document.createElement("span");
    symbol.className = "layer-symbol";
    symbol.textContent = ({container:"▱",button:"▭",label:"T",slider:"━",bar:"▰",arc:"◔",switch:"◉",icon:"★"})[widget.type] || "◇";
    const name = document.createElement("span");
    name.className = "layer-name";
    name.textContent = widget.text || widget.type;
    button.append(symbol, name);
    button.addEventListener("click", event => selectWidget(widget.id, event.shiftKey));
    list.append(button);
  });
}
function updateInspector() {
  const widgets = selectedWidgets();
  const single = widgets.length === 1;
  form.hidden = !single;
  emptyInspector.hidden = widgets.length > 0;
  multiInspector.hidden = widgets.length < 2;
  if (widgets.length > 1) {
    document.querySelector("#selection-count").textContent = `${widgets.length} widgets selected`;
  }
  if (!single) return;
  const widget = widgets[0];
  const colorLabel = document.querySelector("#prop-color-label");
  const textColorLabel = document.querySelector("#prop-text-color-label");
  if (widget.type === "label") {
    colorLabel.textContent = "Font color";
    textColorLabel.textContent = "Background color";
  } else if (widget.type === "button") {
    colorLabel.textContent = "Background color";
    textColorLabel.textContent = "Font color";
  } else if (widget.type === "container") {
    colorLabel.textContent = "Panel background";
    textColorLabel.textContent = "Unused text color";
  } else {
    colorLabel.textContent = "Primary color";
    textColorLabel.textContent = "Text color";
  }
  renderExternalInspector(widget);
  document.querySelectorAll("[data-property]").forEach(row => {
    const property = row.dataset.property;
    const rangeOnly = ["value", "min_value", "max_value"].includes(property);
    const arcOnly = ["start_angle", "end_angle", "rotation"].includes(property);
    const switchOnly = property === "checked";
    const geometryProperty = ["x","y","width","height"].includes(property);
    const eventProperty = property === "event_handler";
    const externalWidget = !["label","button","slider","switch","bar","arc","container","icon"].includes(widget.type);
    row.hidden = (property === "text" && !["label", "button"].includes(widget.type)) ||
      (property === "icon_name" && widget.type !== "icon") ||
      (property === "text_color" && widget.type === "container") ||
      (externalWidget && !geometryProperty) ||
      (eventProperty && !["button","switch","slider","arc"].includes(widget.type)) ||
      (rangeOnly && !["slider","bar","arc"].includes(widget.type)) ||
      (arcOnly && widget.type !== "arc") ||
      (switchOnly && widget.type !== "switch");
  });
  const defaults = {
    value: 50, min_value: 0, max_value: 100, event_handler: "", text_color: "#ffffff", font_size: 0, text_align: widget.type === "button" ? "center" : "left",
    padding: 0, radius: widget.type === "button" ? 7 : 0, border_width: 0,
    border_color: "#000000", bg_opacity: widget.type === "button" ? 255 : 0, text_opacity: 255
  };
  for (const key of Object.keys(fields)) {
    fields[key].value = ["start_angle","end_angle","rotation"].includes(key)
      ? (widget.custom_properties?.[key] ?? ({start_angle:135,end_angle:45,rotation:0})[key])
      : (widget[key] ?? defaults[key] ?? "");
  }
  const iconSelect = document.querySelector("#icon-name");
  if (iconSelect) iconSelect.value = widget.custom_properties?.icon_name || "home";
  const iconSearch = document.querySelector("#icon-search");
  if (iconSearch) iconSearch.value = "";
  if (iconSelect) for (const option of iconSelect.options) option.hidden = false;
}
function updateAlignmentButtons() {
  const enabled = selectedIds.size >= 2;
  document.querySelectorAll("[data-align]").forEach(button => button.disabled = !enabled);
  const canDistribute = selectedIds.size >= 3;
  document.querySelectorAll("[data-distribute]").forEach(button => button.disabled = !canDistribute);
  document.querySelectorAll("[data-layer-order]").forEach(button => button.disabled = selectedIds.size === 0);
}
function selectWidget(id, additive = false) {
  if (additive) {
    if (selectedIds.has(id)) selectedIds.delete(id);
    else selectedIds.add(id);
  } else {
    selectedIds = new Set([id]);
  }
  render();
}
function snapValue(value) {
  if (!document.querySelector("#snap-toggle").checked) return Math.round(value);
  const step = Number(document.querySelector("#grid-size").value);
  return Math.round(value / step) * step;
}
function clampWidget(widget) {
  widget.width = Math.max(12, Math.min(project.display.width, widget.width));
  widget.height = Math.max(12, Math.min(project.display.height, widget.height));
  widget.x = Math.max(0, Math.min(project.display.width - widget.width, widget.x));
  widget.y = Math.max(0, Math.min(project.display.height - widget.height, widget.y));
}
function addWidget(type) {
  const count = currentScreen().widgets.length + 1;
  const widget = {
    id: `${type}_${crypto.randomUUID().slice(0, 8)}`,
    type, x: 30 + (count % 5) * 15, y: 30 + (count % 5) * 15,
    width: ({container:220,button:150,slider:180,bar:180,arc:120,switch:72,label:190,icon:48})[type] || 120,
    height: ({container:140,button:52,slider:32,bar:24,arc:120,switch:40,label:32,icon:48})[type] || 40,
    text: type === "button" ? "Button" : type === "label" ? "New label" : type === "container" ? "" : type,
    color: type === "button" || type === "slider" || type === "switch" || type === "arc" ? "#2563eb" : type === "bar" ? "#16a34a" : type === "container" ? "#202b3b" : "#f4f4f5",
    text_color: "#ffffff", font_size: 0,
    text_align: type === "button" ? "center" : "left",
    padding: type === "button" || type === "container" ? 8 : 0, radius: type === "button" ? 7 : type === "container" ? 10 : 0,
    border_width: 0, border_color: "#000000",
    bg_opacity: type === "button" || type === "container" ? 255 : 0, text_opacity: 255,
    value: 50, min_value: 0, max_value: 100, checked: false, custom_properties: type === "arc" ? {start_angle:135,end_angle:45,rotation:0} : type === "icon" ? {icon_name:"home"} : {}, event_handler: ""
  };
  currentScreen().widgets.push(widget);
  selectedIds = new Set([widget.id]);
  recordState();
  render();
  setStatus("Widget added");
}
function svgPoint(event) {
  const point = canvas.createSVGPoint();
  point.x = event.clientX;
  point.y = event.clientY;
  return point.matrixTransform(canvas.getScreenCTM().inverse());
}
function startGesture(event, handle) {
  const widgets = selectedWidgets();
  if (!widgets.length) return;
  recordState();
  gesture = {
    kind: handle && widgets.length === 1 ? "resize" : "move",
    handle,
    startX: svgPoint(event).x,
    startY: svgPoint(event).y,
    originals: widgets.map(widget => ({
      id: widget.id, x: widget.x, y: widget.y, width: widget.width, height: widget.height
    }))
  };
  canvas.setPointerCapture(event.pointerId);
}
function onPointerDown(event) {
  const group = event.target.closest(".widget");
  if (!group) return;
  const id = group.dataset.id;
  const handle = event.target.getAttribute("data-handle");
  if (event.shiftKey) {
    if (selectedIds.has(id)) selectedIds.delete(id);
    else selectedIds.add(id);
    render();
    event.preventDefault();
    return;
  }
  if (!selectedIds.has(id)) selectedIds = new Set([id]);
  if (!selectedIds.size) {
    render();
    return;
  }
  render();
  startGesture(event, handle);
  event.preventDefault();
}
function onPointerMove(event) {
  if (!gesture) return;
  const point = svgPoint(event);
  const dx = point.x - gesture.startX;
  const dy = point.y - gesture.startY;
  for (const original of gesture.originals) {
    const widget = currentScreen().widgets.find(item => item.id === original.id);
    if (!widget) continue;
    if (gesture.kind === "move") {
      widget.x = snapValue(original.x + dx);
      widget.y = snapValue(original.y + dy);
    } else {
      const h = gesture.handle;
      let left = original.x, top = original.y;
      let right = original.x + original.width, bottom = original.y + original.height;
      if (h.includes("e")) right = snapValue(original.x + original.width + dx);
      if (h.includes("s")) bottom = snapValue(original.y + original.height + dy);
      if (h.includes("w")) left = snapValue(original.x + dx);
      if (h.includes("n")) top = snapValue(original.y + dy);
      const minSize = 12;
      if (right - left < minSize) {
        if (h.includes("w")) left = right - minSize; else right = left + minSize;
      }
      if (bottom - top < minSize) {
        if (h.includes("n")) top = bottom - minSize; else bottom = top + minSize;
      }
      widget.x = left; widget.y = top;
      widget.width = right - left; widget.height = bottom - top;
    }
    clampWidget(widget);
  }
  renderCanvas();
}
function finishGesture() {
  if (!gesture) return;
  gesture = null;
  recordState();
  render();
}
function alignSelection(mode) {
  const widgets = selectedWidgets();
  if (widgets.length < 2) return;
  recordState();
  const left = Math.min(...widgets.map(w => w.x));
  const top = Math.min(...widgets.map(w => w.y));
  const right = Math.max(...widgets.map(w => w.x + w.width));
  const bottom = Math.max(...widgets.map(w => w.y + w.height));
  const centerX = (left + right) / 2;
  const centerY = (top + bottom) / 2;
  for (const widget of widgets) {
    if (mode === "left") widget.x = left;
    if (mode === "center") widget.x = Math.round(centerX - widget.width / 2);
    if (mode === "right") widget.x = right - widget.width;
    if (mode === "top") widget.y = top;
    if (mode === "middle") widget.y = Math.round(centerY - widget.height / 2);
    if (mode === "bottom") widget.y = bottom - widget.height;
    clampWidget(widget);
  }
  recordState();
  render();
  setStatus(`Aligned ${widgets.length} widgets`);
}
function distributeSelection(axis) {
  const widgets = selectedWidgets();
  if (widgets.length < 3) return;
  recordState();
  const ordered = [...widgets].sort((a, b) =>
    axis === "horizontal" ? a.x - b.x : a.y - b.y
  );
  const first = ordered[0];
  const last = ordered[ordered.length - 1];
  const start = axis === "horizontal" ? first.x : first.y;
  const end = axis === "horizontal" ? last.x + last.width : last.y + last.height;
  const totalSize = ordered.reduce((sum, widget) =>
    sum + (axis === "horizontal" ? widget.width : widget.height), 0);
  const gap = (end - start - totalSize) / (ordered.length - 1);
  let cursor = start;
  ordered.forEach((widget, index) => {
    if (axis === "horizontal") widget.x = Math.round(cursor);
    else widget.y = Math.round(cursor);
    cursor += (axis === "horizontal" ? widget.width : widget.height) + gap;
    clampWidget(widget);
  });
  recordState();
  render();
  setStatus(`Distributed ${widgets.length} widgets ${axis}ly`);
}
function changeLayerOrder(direction) {
  const widgets = currentScreen().widgets;
  if (!selectedIds.size || widgets.length < 2) return;
  const before = widgets.map(widget => widget.id).join("|");
  const selected = widgets.filter(widget => selectedIds.has(widget.id));
  const unselected = widgets.filter(widget => !selectedIds.has(widget.id));
  if (direction === "front") {
    widgets.splice(0, widgets.length, ...unselected, ...selected);
  } else if (direction === "back") {
    widgets.splice(0, widgets.length, ...selected, ...unselected);
  } else if (direction === "forward") {
    for (let i = widgets.length - 2; i >= 0; i--) {
      if (selectedIds.has(widgets[i].id) && !selectedIds.has(widgets[i + 1].id)) {
        [widgets[i], widgets[i + 1]] = [widgets[i + 1], widgets[i]];
      }
    }
  } else if (direction === "backward") {
    for (let i = 1; i < widgets.length; i++) {
      if (selectedIds.has(widgets[i].id) && !selectedIds.has(widgets[i - 1].id)) {
        [widgets[i], widgets[i - 1]] = [widgets[i - 1], widgets[i]];
      }
    }
  }
  if (before === widgets.map(widget => widget.id).join("|")) return;
  recordState();
  render();
  const labels = { front: "Brought to front", forward: "Brought forward", backward: "Sent backward", back: "Sent to back" };
  setStatus(labels[direction]);
}
function duplicateSelection() {
  const widgets = selectedWidgets();
  if (!widgets.length) return;
  internalClipboard = widgets.map(widget => ({ ...widget }));
  pasteSelection();
}

function copySelection() {
  const widgets = selectedWidgets();
  if (!widgets.length) return;
  internalClipboard = widgets.map(widget => ({ ...widget }));
  setStatus(`${widgets.length} widget${widgets.length === 1 ? "" : "s"} copied`);
}
function pasteSelection() {
  if (!internalClipboard.length) return;
  const pasted = internalClipboard.map((source, index) => ({
    ...source,
    id: `${source.type}_${crypto.randomUUID().slice(0, 8)}`,
    x: source.x + 10,
    y: source.y + 10
  }));
  pasted.forEach(clampWidget);
  currentScreen().widgets.push(...pasted);
  selectedIds = new Set(pasted.map(widget => widget.id));
  recordState();
  render();
  setStatus(`${pasted.length} widget${pasted.length === 1 ? "" : "s"} pasted`);
}

document.querySelectorAll("[data-add]").forEach(button =>
  button.addEventListener("click", () => addWidget(button.dataset.add)));
document.querySelectorAll("[data-align]").forEach(button =>
  button.addEventListener("click", () => alignSelection(button.dataset.align)));
document.querySelectorAll("[data-distribute]").forEach(button =>
  button.addEventListener("click", () => distributeSelection(button.dataset.distribute)));
document.querySelectorAll("[data-layer-order]").forEach(button =>
  button.addEventListener("click", () => changeLayerOrder(button.dataset.layerOrder)));
layer.addEventListener("pointerdown", onPointerDown);
canvas.addEventListener("pointermove", onPointerMove);
canvas.addEventListener("pointerup", finishGesture);
canvas.addEventListener("pointercancel", finishGesture);

const iconSelect = document.querySelector("#icon-name");
const iconSearch = document.querySelector("#icon-search");
if (iconSelect) {
  iconSelect.addEventListener("change", () => {
    const widget = selectedWidget();
    if (!widget || widget.type !== "icon") return;
    recordState();
    widget.custom_properties.icon_name = iconSelect.value;
    render();
  });
}
if (iconSearch && iconSelect) {
  iconSearch.addEventListener("input", () => {
    const query = iconSearch.value.trim().toLowerCase();
    for (const option of iconSelect.options) {
      option.hidden = query !== "" && !option.textContent.toLowerCase().includes(query);
    }
    const selected = [...iconSelect.options].find(option => option.value === iconSelect.value);
    if (selected) selected.hidden = false;
  });
}
for (const [key, input] of Object.entries(fields)) {
  input.addEventListener("focus", () => {
    clearTimeout(editTimer);
    recordState();
  });
  input.addEventListener("input", () => {
    const widget = selectedWidget();
    if (!widget) return;
    const numericKeys = ["x", "y", "width", "height", "font_size", "padding", "radius", "border_width", "bg_opacity", "text_opacity", "value", "min_value", "max_value", "start_angle", "end_angle", "rotation"];
    if (key === "checked") { widget.checked = input.value === "true";
    } else if (numericKeys.includes(key)) {
      const limits = { value: 100000, min_value: 100000, max_value: 100000, font_size: 32, padding: 100, radius: 100, border_width: 20, bg_opacity: 255, text_opacity: 255, start_angle:360, end_angle:360, rotation:360 };
      const minimum = key === "width" || key === "height" ? 12 : 0;
      const value = Math.max(minimum, Math.min(limits[key] ?? 100000, Number(input.value) || 0));
      if (["start_angle","end_angle","rotation"].includes(key)) widget.custom_properties[key] = value;
      else widget[key] = value;
      if (["x", "y", "width", "height"].includes(key)) clampWidget(widget);
    } else {
      widget[key] = input.value;
      if (key === "text_color" && widget.type === "label" && (widget.bg_opacity ?? 0) === 0) {
        widget.bg_opacity = 255;
        fields.bg_opacity.value = 255;
      }
    }
    renderCanvas();
    renderLayers();
    clearTimeout(editTimer);
    editTimer = setTimeout(recordState, 400);
  });
  input.addEventListener("blur", () => {
    clearTimeout(editTimer);
    recordState();
  });
}
document.querySelector("#properties-form").addEventListener("input", event => {
  const name = event.target.dataset.externalProperty;
  const widget = selectedWidget();
  if (!name || !widget || !widget.custom_properties) return;
  const definition = externalPackages.find(item => item.manifest.id === widget.type)?.manifest.properties.find(item => item.name === name);
  if (!definition) return;
  let value = event.target.value;
  if (definition.type === "number") value = Number(value);
  if (definition.type === "boolean") value = value === "true";
  widget.custom_properties[name] = value;
  renderCanvas(); renderLayers();
  clearTimeout(editTimer); editTimer = setTimeout(recordState, 400);
});
document.querySelector("#delete-button").addEventListener("click", () => {
  if (!selectedIds.size) return;
  currentScreen().widgets = currentScreen().widgets.filter(widget => !selectedIds.has(widget.id));
  selectedIds.clear();
  recordState();
  render();
  setStatus("Widget(s) deleted");
});
document.querySelector("#undo-button").addEventListener("click", undo);
document.querySelector("#redo-button").addEventListener("click", redo);

document.addEventListener("keydown", event => {
  const tag = event.target.tagName;
  const editing = ["INPUT", "TEXTAREA", "SELECT"].includes(tag) || event.target.isContentEditable;
  if (editing) return;
  const command = event.ctrlKey || event.metaKey;
  if (command && event.key.toLowerCase() === "z") {
    event.preventDefault();
    event.shiftKey ? redo() : undo();
  } else if (command && event.key.toLowerCase() === "y") {
    event.preventDefault();
    redo();
  } else if (command && event.key.toLowerCase() === "c") {
    event.preventDefault();
    copySelection();
  } else if (command && event.key.toLowerCase() === "v") {
    event.preventDefault();
    pasteSelection();
  } else if (command && event.key.toLowerCase() === "d") {
    event.preventDefault();
    duplicateSelection();
  } else if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key) && selectedIds.size) {
    event.preventDefault();
    const amount = event.shiftKey ? 10 : 1;
    const dx = event.key === "ArrowLeft" ? -amount : event.key === "ArrowRight" ? amount : 0;
    const dy = event.key === "ArrowUp" ? -amount : event.key === "ArrowDown" ? amount : 0;
    recordState();
    selectedWidgets().forEach(widget => {
      widget.x += dx;
      widget.y += dy;
      clampWidget(widget);
    });
    recordState();
    render();
    setStatus(`Moved ${selectedIds.size} widget${selectedIds.size === 1 ? "" : "s"}`);
  } else if ((event.key === "Delete" || event.key === "Backspace") && selectedIds.size) {
    event.preventDefault();
    document.querySelector("#delete-button").click();
  } else if (event.key === "Escape" && selectedIds.size) {
    selectedIds.clear();
    render();
  }
});

function applyDisplayDimension(dimension, rawValue) {
  const value = Math.max(64, Math.min(4096, Math.round(Number(rawValue) || 64)));
  if (project.display[dimension] === value) return;
  recordState();
  project.display[dimension] = value;
  currentScreen().widgets.forEach(clampWidget);
  recordState();
  render();
}
document.querySelector("#display-width").addEventListener("change", event => applyDisplayDimension("width", event.target.value));
document.querySelector("#display-height").addEventListener("change", event => applyDisplayDimension("height", event.target.value));
const projectNameInput = document.querySelector("#project-name");
if (projectNameInput) {
  projectNameInput.addEventListener("focus", () => {
    clearTimeout(editTimer);
    recordState();
  });
  projectNameInput.addEventListener("input", () => {
    if (!project) return;
    project.name = projectNameInput.value;
    document.title = project.name ? `${project.name} — TinyUI Studio` : "TinyUI Studio";
    clearTimeout(editTimer);
    editTimer = setTimeout(recordState, 400);
  });
  projectNameInput.addEventListener("blur", () => {
    if (!project) return;
    clearTimeout(editTimer);
    project.name = projectNameInput.value.trim() || "Untitled Project";
    projectNameInput.value = project.name;
    document.title = `${project.name} — TinyUI Studio`;
    recordState();
  });
  projectNameInput.addEventListener("keydown", event => {
    if (event.key === "Enter") {
      event.preventDefault();
      projectNameInput.blur();
    }
  });
}

async function loadProject() {
  const packageResponse = await fetch("/api/external-widgets");
  if (!packageResponse.ok) throw new Error("Could not load external widget packages");
  externalPackages = await packageResponse.json();
  renderExternalToolbox();
  const response = await fetch("/api/project");
  if (!response.ok) throw new Error("Could not load project");
  project = normalizeProject(await response.json());
  selectedIds.clear();
  history.length = 0;
  future.length = 0;
  history.push(snapshot());
  updateHistoryButtons();
  render();
}
async function saveProject(showMessage = true) {
  setStatus("Saving…");
  const response = await fetch("/api/project", {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(serializeProject(project), null, 2)
  });
  if (!response.ok) throw new Error(await response.text());
  setStatus("Saved");
  if (showMessage) showToast("Project saved successfully.");
}
document.querySelector("#save-button").addEventListener("click", async () => {
  try {
    await saveProject(true);
  } catch (error) {
    setStatus(error.message, true);
    showToast(`Could not save project: ${error.message}`, true);
  }
});
document.querySelector("#web-preview-button").addEventListener("click", async () => {
  const popup = window.open("about:blank", "_blank");
  try {
    await saveProject(false);
    if (popup) popup.location.href = "/web";
    else showToast("Allow pop-ups to open the web preview.", true);
  } catch (error) {
    if (popup) popup.close();
    setStatus(error.message, true);
    showToast(`Could not open web preview: ${error.message}`, true);
  }
});
document.querySelector("#load-button").addEventListener("click", async () => {
  try {
    await loadProject();
    showToast("Project loaded successfully.");
  } catch (error) {
    showToast(`Could not load project: ${error.message}`, true);
  }
});
loadProject().catch(error => showToast(`Could not load project: ${error.message}`, true));


async function generateCode() {
  const outputDir = document.querySelector("#export-directory").value.trim();
  if (!outputDir) {
    setStatus("Enter an export directory", true);
    document.querySelector("#export-directory").focus();
    return;
  }

  try {
    setStatus("Generating LVGL 9 C and web target...");
    const response = await fetch("/api/generate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ project: serializeProject(project), output_dir: outputDir })
    });

    if (!response.ok) {
      const message = await response.text();
      throw new Error(message || "Code generation failed");
    }

    const result = await response.json();
    setStatus(`Generated ${result.files?.length || 8} files in ${result.directory}`);
    showToast(`LVGL C and HTML/htmx web target generated successfully in ${result.directory}`);
  } catch (error) {
    setStatus(`Generate failed: ${error.message}`, true);
    showToast(`Code generation failed: ${error.message}`, true);
  }
}

document.querySelector("#generate-code").addEventListener("click", generateCode);


// Import only supported individual widgets from an EEZ Studio LVGL project.
const importEezButton = document.querySelector("#import-eez-button");
const importEezFile = document.querySelector("#import-eez-file");
importEezButton.addEventListener("click", () => importEezFile.click());
importEezFile.addEventListener("change", async () => {
  const file = importEezFile.files?.[0];
  if (!file) return;
  try {
    const source = JSON.parse(await file.text());
    const response = await fetch("/api/import/eez-lvgl", {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify(source)
    });
    if (!response.ok) throw new Error(await response.text());
    const result = await response.json();
    const imported = normalizeProject({
      format_version: 2, name: "EEZ import", target: "lvgl", display: project.display,
      screens: [{ id: "import", name: "Import", widgets: result.widgets }]
    }).screens[0].widgets;
    const existing = new Set(currentScreen().widgets.map(widget => widget.id));
    for (const widget of imported) {
      const base = widget.id; let suffix = 2;
      while (existing.has(widget.id)) widget.id = `${base}_${suffix++}`;
      existing.add(widget.id);
      widget.x = Math.max(0, Math.min(project.display.width - widget.width, widget.x));
      widget.y = Math.max(0, Math.min(project.display.height - widget.height, widget.y));
    }
    recordState();
    currentScreen().widgets.push(...imported);
    selectedIds = new Set(imported.map(widget => widget.id));
    render();
    const report = document.querySelector("#import-report");
    report.replaceChildren();
    const heading = document.createElement("strong");
    heading.textContent = `EEZ LVGL import: ${result.imported} imported, ${result.skipped} unsupported skipped`;
    report.append(heading);
    if (result.warnings.length) {
      const list = document.createElement("ul");
      for (const warning of result.warnings) { const item = document.createElement("li"); item.textContent = warning; list.append(item); }
      report.append(list);
    } else {
      const note = document.createElement("span"); note.textContent = "No import warnings."; report.append(note);
    }
    report.hidden = false;
    showToast(`Imported ${result.imported} EEZ LVGL widget(s).`, result.warnings.length > 0 || result.skipped > 0);
  } catch (error) {
    showToast(`EEZ import failed: ${error.message}`, true);
    const report = document.querySelector("#import-report");
    report.replaceChildren();
    const heading = document.createElement("strong"); heading.textContent = "EEZ LVGL import failed";
    const detail = document.createElement("span"); detail.textContent = error.message;
    report.append(heading, detail); report.hidden = false;
  } finally {
    importEezFile.value = "";
  }
});
