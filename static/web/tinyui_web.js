(function () {
  "use strict";

  const body = document.body;
  const API_BASE = (() => {
    if (window.TINYUI_API_BASE) {
      return String(window.TINYUI_API_BASE).replace(/\/$/, "");
    }
    const configured = (body && body.dataset.tinyuiApi) || "/api/tinyui";
    return configured.replace(/\/$/, "");
  })();

  function rootOf(element) {
    return element && element.closest ? element.closest("[data-tinyui-id]") : null;
  }

  function num(value, fallback) {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : fallback;
  }

  function clamp(value, min, max) {
    return Math.min(max, Math.max(min, value));
  }

  function ratioOf(min, max, value) {
    if (!(max > min)) return 0;
    return clamp((value - min) / (max - min), 0, 1);
  }

  let statusTimer = null;
  function setStatus(message, error) {
    const node = document.getElementById("tinyui-status");
    if (!node) return;
    window.clearTimeout(statusTimer);
    if (!message) {
      node.hidden = true;
      node.textContent = "";
      return;
    }
    node.textContent = message;
    node.classList.toggle("error", Boolean(error));
    node.hidden = false;
    if (!error) {
      statusTimer = window.setTimeout(() => {
        node.hidden = true;
      }, 2500);
    }
  }

  function emitLocal(root, eventName, detail) {
    if (!root) return;
    const payload = Object.assign(
      {
        widgetId: root.dataset.tinyuiId,
        widgetType: root.dataset.tinyuiType,
        event: eventName
      },
      detail || {}
    );
    root.dispatchEvent(
      new CustomEvent("tinyui:event", { bubbles: true, detail: payload })
    );
  }

  function sendEvent(root, eventName, extras) {
    if (!root) return;
    const values = Object.assign(
      { widget: root.dataset.tinyuiId, event: eventName },
      extras || {}
    );
    if (!window.htmx) {
      setStatus("htmx is not available; cannot send display events to the Rust backend.", true);
      return;
    }
    try {
      window.htmx.ajax("POST", API_BASE + "/event", {
        source: root,
        target: "#" + root.id,
        swap: "outerHTML",
        values
      });
    } catch (error) {
      setStatus("Event request failed: " + (error && error.message ? error.message : error), true);
    }
  }

  function updateSlider(root, input) {
    const min = num(input.min, 0);
    const max = num(input.max, 100);
    const value = num(input.value, 0);
    root.style.setProperty("--tinyui-ratio", ratioOf(min, max, value).toFixed(4));
    input.setAttribute("aria-valuetext", String(value));
  }

  function updateArc(root, value) {
    const min = num(root.dataset.min, 0);
    const max = num(root.dataset.max, 100);
    const clamped = Math.round(clamp(value, min, max));
    const ratio = ratioOf(min, max, clamped);
    root.dataset.value = String(clamped);
    const svg = root.querySelector(".tinyui-arc-svg");
    if (svg) svg.setAttribute("aria-valuenow", String(clamped));
    const indicator = root.querySelector(".tinyui-arc-indicator");
    if (indicator) {
      const circumference = num(root.dataset.circumference, 0);
      const span = num(root.dataset.span, 360);
      if (circumference > 0) {
        const dash = ratio * (span / 360) * circumference;
        indicator.setAttribute("stroke-dasharray", dash.toFixed(2) + " " + circumference.toFixed(2));
      }
    }
    return clamped;
  }

  function arcValueFromPointer(root, clientX, clientY) {
    const svg = root.querySelector(".tinyui-arc-svg");
    if (!svg) return null;
    const rect = svg.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const width = num(root.dataset.width, rect.width);
    const height = num(root.dataset.height, rect.height);
    const cx = width / 2;
    const cy = height / 2;
    const x = ((clientX - rect.left) / rect.width) * width;
    const y = ((clientY - rect.top) / rect.height) * height;
    const raw = (Math.atan2(y - cy, x - cx) * 180) / Math.PI;
    const angle = ((raw % 360) + 360) % 360;
    const start = num(root.dataset.start, 135);
    const end = num(root.dataset.end, 45);
    const rotation = num(root.dataset.rotation, 0);
    let span = (((end - start) % 360) + 360) % 360;
    if (span === 0) span = 360;
    let relative = (((angle - (start + rotation)) % 360) + 360) % 360;
    if (relative > span) {
      const gap = 360 - span;
      relative = relative < span + gap / 2 ? span : 0;
    }
    const ratio = span === 0 ? 0 : relative / span;
    const min = num(root.dataset.min, 0);
    const max = num(root.dataset.max, 100);
    return Math.round(min + ratio * (max - min));
  }

  let activeArc = null;

  function onArcPointerMove(event) {
    if (!activeArc) return;
    const value = arcValueFromPointer(activeArc.root, event.clientX, event.clientY);
    if (value === null) return;
    activeArc.value = updateArc(activeArc.root, value);
  }

  function endArc(send) {
    if (!activeArc) return;
    const { root, value, original } = activeArc;
    activeArc = null;
    document.removeEventListener("pointermove", onArcPointerMove);
    document.removeEventListener("pointerup", onArcPointerUp);
    document.removeEventListener("pointercancel", onArcPointerUp);
    if (!send || value === original) return;
    emitLocal(root, "value_changed", { value });
    sendEvent(root, "value_changed", { value: String(value) });
  }

  function onArcPointerUp(event) {
    if (!activeArc) return;
    if (activeArc.pointerId != null && event.pointerId !== activeArc.pointerId) return;
    endArc(event.type !== "pointercancel");
  }

  function startArc(event, root) {
    if (root.classList.contains("tinyui-disabled") || root.hidden) return;
    const value = arcValueFromPointer(root, event.clientX, event.clientY);
    if (value === null) return;
    const original = num(root.dataset.value, value);
    activeArc = { root, pointerId: event.pointerId, value, original };
    activeArc.value = updateArc(root, value);
    document.addEventListener("pointermove", onArcPointerMove);
    document.addEventListener("pointerup", onArcPointerUp);
    document.addEventListener("pointercancel", onArcPointerUp);
    event.preventDefault();
  }

  function handleArcKey(event, root) {
    if (root.classList.contains("tinyui-disabled") || root.hidden) return;
    const min = num(root.dataset.min, 0);
    const max = num(root.dataset.max, 100);
    const step = event.shiftKey ? Math.max(1, Math.round((max - min) / 10)) : 1;
    const current = num(root.dataset.value, min);
    let next = null;
    if (event.key === "ArrowRight" || event.key === "ArrowUp") next = current + step;
    else if (event.key === "ArrowLeft" || event.key === "ArrowDown") next = current - step;
    else if (event.key === "Home") next = min;
    else if (event.key === "End") next = max;
    if (next === null) return;
    event.preventDefault();
    const value = updateArc(root, next);
    emitLocal(root, "value_changed", { value });
    sendEvent(root, "value_changed", { value: String(value) });
  }

  document.addEventListener("input", event => {
    const input = event.target.closest ? event.target.closest('input[data-tinyui-control="slider"]') : null;
    if (!input) return;
    const root = rootOf(input);
    if (!root) return;
    updateSlider(root, input);
    emitLocal(root, "input", { value: num(input.value, 0) });
  });

  document.addEventListener("change", event => {
    const slider = event.target.closest ? event.target.closest('input[data-tinyui-control="slider"]') : null;
    if (slider) {
      const root = rootOf(slider);
      if (!root || root.classList.contains("tinyui-disabled")) return;
      updateSlider(root, slider);
      const value = Math.round(num(slider.value, 0));
      emitLocal(root, "value_changed", { value });
      sendEvent(root, "value_changed", { value: String(value) });
      return;
    }
    const toggle = event.target.closest ? event.target.closest('input[data-tinyui-control="switch"]') : null;
    if (toggle) {
      const root = rootOf(toggle);
      if (!root || root.classList.contains("tinyui-disabled")) return;
      emitLocal(root, "value_changed", { checked: toggle.checked, value: toggle.checked ? 1 : 0 });
      sendEvent(root, "value_changed", {
        checked: toggle.checked ? "true" : "false",
        value: toggle.checked ? "1" : "0"
      });
    }
  });

  document.addEventListener("click", event => {
    const button = event.target.closest ? event.target.closest('button[data-tinyui-control="button"]') : null;
    if (!button) return;
    if (button.disabled || button.classList.contains("tinyui-disabled")) return;
    emitLocal(button, "clicked", {});
    if (!window.htmx) sendEvent(button, "clicked", {});
  });

  document.addEventListener("pointerdown", event => {
    const arc = event.target.closest ? event.target.closest('[data-tinyui-control="arc"]') : null;
    if (arc) startArc(event, arc);
  });

  document.addEventListener("keydown", event => {
    const arc = event.target.closest ? event.target.closest('[data-tinyui-control="arc"]') : null;
    if (arc) handleArcKey(event, arc);
  });

  document.addEventListener("htmx:afterRequest", event => {
    const xhr = event.detail && event.detail.xhr;
    if (!xhr) return;
    const revision = xhr.getResponseHeader ? xhr.getResponseHeader("X-TinyUI-Revision") : null;
    if (revision && body) body.dataset.tinyuiRevision = revision;
    if (xhr.status === 0) setStatus("The Rust display backend is unreachable.", true);
  });

  document.addEventListener("htmx:responseError", event => {
    const xhr = event.detail && event.detail.xhr;
    const detail = xhr && xhr.responseText ? xhr.responseText.trim() : "";
    setStatus("Display event failed" + (detail ? ": " + detail : "."), true);
  });

  document.addEventListener("htmx:sendError", () => {
    setStatus("The Rust display backend is unreachable.", true);
  });
})();
