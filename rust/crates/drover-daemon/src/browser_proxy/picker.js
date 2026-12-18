// Drover Design Mode picker. The browser proxy puts this into every HTML page of a dev server shown in Drover's
// Browser view; it does nothing unless the page sits in a frame and the parent (the Drover UI) talks to it first.
// The Electron window runs it itself in its page view and talks through `window.__droverBridge` (its preload)
// instead of postMessage: {post(msg), onMessage(fn)}.
// Parent -> page: {drover:"hello"} | {drover:"design", on} | {drover:"nav", action:"back"|"forward"|"reload"}
// Page -> parent: {drover:"location", href, title} | {drover:"pick", payload} | {drover:"design", on}
(function () {
  "use strict";
  var bridge = window.__droverBridge || null;
  if ((!bridge && window.parent === window) || window.__droverPicker) return;
  window.__droverPicker = true;
  var parentOrigin = null, on = false, hovered = null, box = null, label = null;
  var STYLE_KEYS = ["display", "position", "width", "height", "margin", "padding", "color", "background-color",
    "background-image", "font-family", "font-size", "font-weight", "line-height", "text-align", "border", "border-radius",
    "box-shadow", "gap", "flex-direction", "justify-content", "align-items", "grid-template-columns", "opacity", "z-index"];

  function post(msg) {
    if (bridge) bridge.post(msg);
    else if (parentOrigin) window.parent.postMessage(msg, parentOrigin);
  }
  function sendLocation() { post({ drover: "location", href: location.href, title: document.title }); }

  ["pushState", "replaceState"].forEach(function (k) {
    var orig = history[k];
    history[k] = function () { var r = orig.apply(this, arguments); setTimeout(sendLocation, 0); return r; };
  });
  window.addEventListener("popstate", sendLocation);
  window.addEventListener("hashchange", sendLocation);

  function ours(el) { return el === box || el === label; }

  function ensureOverlay() {
    if (box) return;
    box = document.createElement("div");
    label = document.createElement("div");
    var common = "position:fixed;pointer-events:none;z-index:2147483647;";
    box.style.cssText = common + "border:2px solid #4f8cff;background:rgba(79,140,255,.12);border-radius:2px;display:none";
    label.style.cssText = common + "font:11px/1.6 ui-monospace,monospace;background:#4f8cff;color:#fff;padding:0 6px;" +
      "border-radius:3px;white-space:nowrap;display:none;max-width:60vw;overflow:hidden;text-overflow:ellipsis";
    document.documentElement.appendChild(box);
    document.documentElement.appendChild(label);
  }

  function shortName(el) {
    var s = el.tagName.toLowerCase();
    if (el.id) s += "#" + el.id;
    var cls = typeof el.className === "string" ? el.className.trim().split(/\s+/).filter(Boolean).slice(0, 3) : [];
    if (cls.length) s += "." + cls.join(".");
    return s;
  }

  function show(el) {
    ensureOverlay();
    var r = el.getBoundingClientRect();
    box.style.display = label.style.display = "block";
    box.style.left = r.left + "px"; box.style.top = r.top + "px";
    box.style.width = r.width + "px"; box.style.height = r.height + "px";
    label.textContent = shortName(el) + "  " + Math.round(r.width) + "\u00d7" + Math.round(r.height);
    label.style.left = Math.max(0, r.left) + "px";
    label.style.top = (r.top > 20 ? r.top - 20 : r.bottom + 2) + "px";
  }

  function hide() { if (box) box.style.display = label.style.display = "none"; hovered = null; }

  function cssEscape(s) { return window.CSS && CSS.escape ? CSS.escape(s) : s.replace(/[^\w-]/g, "\\$&"); }

  function unique(sel, el) { try { var m = document.querySelectorAll(sel); return m.length === 1 && m[0] === el; } catch (e) { return false; } }

  // Shortest stable selector: unique id, a test id, else a tag:nth-of-type path up to an element with a unique id.
  function selectorOf(el) {
    if (el.id && unique("#" + cssEscape(el.id), el)) return "#" + cssEscape(el.id);
    var tid = el.getAttribute("data-testid");
    if (tid && unique('[data-testid="' + tid.replace(/"/g, '\\"') + '"]', el)) return '[data-testid="' + tid.replace(/"/g, '\\"') + '"]';
    var parts = [], cur = el;
    while (cur && cur.nodeType === 1 && cur !== document.documentElement) {
      if (cur !== el && cur.id && unique("#" + cssEscape(cur.id), cur)) { parts.unshift("#" + cssEscape(cur.id)); break; }
      var seg = cur.tagName.toLowerCase(), parent = cur.parentElement;
      if (parent) {
        var same = Array.prototype.filter.call(parent.children, function (c) { return c.tagName === cur.tagName; });
        if (same.length > 1) seg += ":nth-of-type(" + (same.indexOf(cur) + 1) + ")";
      }
      parts.unshift(seg);
      cur = parent;
    }
    return parts.join(" > ");
  }

  // React development builds can expose a JSX creation stack instead of _debugSource.
  function jsxLocation(fiber) {
    var stack = fiber._debugStack && fiber._debugStack.stack;
    if (typeof stack !== "string") return null;
    for (var frame of stack.split("\n").slice(1, 18)) {
      var match = frame.match(/(?:\(|\s)((?:https?:\/\/|file:\/\/|\/)[^()]+?):(\d+):(\d+)\)?$/);
      if (!match || /node_modules|react-dom|\/@vite\//.test(match[1])) continue;
      try {
        var path = decodeURIComponent(new URL(match[1], location.href).pathname);
        if (!/\.(?:[jt]sx?|vue|svelte|astro)$/i.test(path) || /\/(?:dist|assets)\//.test(path)) continue;
        if (path.startsWith("/@fs/")) path = path.slice(4);
        else if (path.startsWith("/src/") || path.startsWith("/app/")) path = path.slice(1);
        return { file: path, line: Number(match[2]), column: Number(match[3]) };
      } catch { /* frame has no usable source URL */ }
    }
    return null;
  }

  // Best-effort source location and component names from dev builds (React, Vue, Svelte, inspector plugins).
  function sourceOf(el) {
    var out = { file: null, line: null, column: null, components: [] };
    for (var cur = el; cur && cur.nodeType === 1 && !out.file; cur = cur.parentElement) {
      var attr = cur.getAttribute("data-source") || cur.getAttribute("data-v-inspector") || cur.getAttribute("data-inspector-relative-path") || cur.getAttribute("data-astro-source-file") || cur.getAttribute("data-lov-path");
      if (attr) {
        var line = cur.getAttribute("data-inspector-line") || cur.getAttribute("data-astro-source-loc") || cur.getAttribute("data-lov-line");
        var m = /^(.*?)(?::(\d+))?(?::(\d+))?$/.exec(line ? [attr, line, cur.getAttribute("data-inspector-column")].filter(Boolean).join(":") : attr);
        if (m) { out.file = m[1]; out.line = m[2] ? +m[2] : null; out.column = m[3] ? +m[3] : null; }
      }
      if (!out.file && cur.__svelte_meta && cur.__svelte_meta.loc) {
        var loc = cur.__svelte_meta.loc; out.file = loc.file; out.line = loc.line + 1; out.column = loc.column + 1;
      }
    }
    var key = Object.keys(el).find(function (k) { return k.indexOf("__reactFiber$") === 0; });
    for (var f = key ? el[key] : null, n = 0; f && n < 60; f = f.return, n++) {
      if (!out.file && f._debugSource) { out.file = f._debugSource.fileName; out.line = f._debugSource.lineNumber; out.column = f._debugSource.columnNumber || null; }
      if (!out.file) {
        var jsx = jsxLocation(f);
        if (jsx) Object.assign(out, jsx);
      }
      var t = f.type;
      var name = t && typeof t !== "string" ? (t.displayName || t.name || (t.render && (t.render.displayName || t.render.name))) : null;
      if (name && out.components.length < 6 && out.components[out.components.length - 1] !== name) out.components.push(name);
    }
    var vue = null;
    for (var host = el; host && !vue; host = host.parentElement) vue = host.__vueParentComponent;
    for (var v = vue, k = 0; v && k < 20; v = v.parent, k++) {
      var vt = v.type || {};
      if (!out.file && vt.__file) out.file = vt.__file;
      var vn = vt.name || vt.__name;
      if (vn && out.components.length < 6) out.components.push(vn);
    }
    if (!out.components.length) {
      var owner = el.closest("[data-component-name],[data-lov-name]");
      var component = owner && (owner.getAttribute("data-component-name") || owner.getAttribute("data-lov-name"));
      if (component) out.components.push(component);
    }
    return out;
  }

  function trimmedHtml(el) {
    var html = el.outerHTML || "";
    if (html.length <= 4000) return html;
    var open = html.slice(0, html.indexOf(">") + 1);
    return open.length < 3900 ? open + " \u2026 (" + el.children.length + " children) \u2026 </" + el.tagName.toLowerCase() + ">" : html.slice(0, 4000) + " \u2026";
  }

  function payloadOf(el) {
    var r = el.getBoundingClientRect(), cs = getComputedStyle(el), styles = {};
    STYLE_KEYS.forEach(function (k) {
      var v = cs.getPropertyValue(k);
      if (v && v !== "none" && v !== "normal" && v !== "auto" && v !== "0px" && v !== "rgba(0, 0, 0, 0)") styles[k] = v;
    });
    var kids = Array.prototype.slice.call(el.children, 0, 8).map(shortName);
    return {
      url: location.href, title: document.title, tag: el.tagName.toLowerCase(), name: shortName(el),
      selector: selectorOf(el), text: (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 300),
      html: trimmedHtml(el), parent: el.parentElement ? shortName(el.parentElement) : null, children: kids,
      rect: { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) },
      styles: styles, source: sourceOf(el),
      lookup: ["data-testid", "data-test", "data-cy", "aria-label", "id"].map(function (attr) {
        var value = el.getAttribute(attr);
        return value && attr + "=" + JSON.stringify(value.slice(0, 160));
      }).filter(Boolean),
    };
  }

  var previousCursor = "";
  function setOn(v) {
    if (on === !!v) return;
    on = !!v;
    if (on) previousCursor = document.documentElement.style.cursor;
    else hide();
    document.documentElement.style.cursor = on ? "crosshair" : previousCursor;
  }

  function target(e) {
    var el = e.composedPath ? e.composedPath()[0] : e.target;
    return el && el.nodeType === 1 && !ours(el) ? el : null;
  }

  function block(e) { if (!on) return; e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation(); }

  document.addEventListener("mousemove", function (e) {
    if (!on) return;
    var el = target(e);
    if (el && el !== hovered) { hovered = el; show(el); }
  }, true);
  ["mousedown", "mouseup", "pointerdown", "pointerup", "dblclick", "submit", "auxclick"].forEach(function (t) {
    document.addEventListener(t, block, true);
  });
  document.addEventListener("click", function (e) {
    if (!on) return;
    block(e);
    var el = target(e);
    if (!el) return;
    post({ drover: "pick", payload: payloadOf(el) });
    setOn(false);
    post({ drover: "design", on: false });
  }, true);
  document.addEventListener("keydown", function (e) {
    if (on && e.key === "Escape") { block(e); setOn(false); post({ drover: "design", on: false }); }
  }, true);
  window.addEventListener("scroll", function () { if (on && hovered) show(hovered); }, true);

  function handle(d) {
    if (d.drover === "hello") sendLocation();
    else if (d.drover === "design") setOn(d.on);
    else if (d.drover === "nav") {
      if (d.action === "back") history.back();
      else if (d.action === "forward") history.forward();
      else if (d.action === "reload") location.reload();
    }
  }

  if (bridge) {
    bridge.onMessage(function (d) { if (d && typeof d.drover === "string") handle(d); });
    return;
  }
  window.addEventListener("message", function (e) {
    if (e.source !== window.parent || !e.data || typeof e.data.drover !== "string") return;
    if (e.data.drover === "hello") parentOrigin = e.origin;
    else if (e.origin !== parentOrigin) return;
    handle(e.data);
  });
})();
