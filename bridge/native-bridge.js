// cables-native live control bridge (browser side).
//
// Runs in a page that has the same patch loaded as `cables-native play --control`: an exported patch page
// (`mise r bridge:serve -- <export dir>` injects this file) or the cables.gl editor (paste into the DevTools
// console). It forwards port changes to the native player over a WebSocket; the player applies them before its
// next frame. Ops are addressed by op id + port name, which are the same in both runtimes.
//
// Two ways to use it:
//   1. the same patch on both sides: sidebar values (and parameter edits) go to the same op/port natively
//   2. a separate control patch: its patch variables (Ops.Vars.VarSet*) go by name to the render patch, which reads
//      them with Ops.Vars.VarGet* (mode "vars": nothing op-specific is sent)
// What is forwarded, by mode:
//   - "sidebar" (default): patch variables + outputs of Ops.Sidebar.* ops (sliders, toggles, buttons, …)
//   - "vars": patch variables only
//   - "all": like "sidebar", plus every change of an unlinked input port (parameter edits in the editor)
// Console API: NativeBridge.mode = "sidebar" | "vars" | "all";  NativeBridge.pauseRendering(true|false);
//              NativeBridge.set(opId, port, value);  NativeBridge.trigger(opId, port);  NativeBridge.close()
// URL: window.NATIVE_BRIDGE_URL before loading, or ?nativeBridge=ws://host:port on the page (default ws://127.0.0.1:9123)
(() => {
  if (window.NativeBridge) window.NativeBridge.close();
  const params = new URLSearchParams(location.search);
  const url = window.NATIVE_BRIDGE_URL || params.get("nativeBridge") || "ws://127.0.0.1:9123";
  const DIR_OUT = 1;
  const TYPE_TRIGGER = 1;

  const bridge = {
    mode: params.get("nativeBridgeMode") || "sidebar",
    sent: 0,
    ws: null,
    queue: [],
    closed: false,
    patch() {
      if (window.gui && typeof gui.corePatch === "function") return gui.corePatch(); // editor
      if (window.CABLES) return CABLES.patch || (CABLES.patches && Object.values(CABLES.patches)[0]) || null;
      return null;
    },
    send(msg) {
      if (this.closed) return;
      const s = JSON.stringify(msg);
      if (this.ws && this.ws.readyState === 1) this.ws.send(s);
      else if (this.queue.length < 1000) this.queue.push(s);
      this.sent++;
    },
    set(op, port, value) { this.send({ op, port, value }); },
    setVar(name, value) { this.send({ var: name, value }); },
    trigger(op, port) { this.send({ op, port, trigger: true }); },
    /** The browser does not need to draw while the native player renders. */
    pauseRendering(on = true) {
      const p = this.patch();
      if (p) on ? p.pause() : p.resume();
    },
    close() {
      this.closed = true;
      restore();
      if (this.ws) this.ws.close();
    },
  };

  // --- connection (reconnects every 2 s) ---
  function connect() {
    if (bridge.closed) return;
    const ws = new WebSocket(url);
    bridge.ws = ws;
    ws.onopen = () => {
      console.log("[native-bridge] connected to", url);
      ws.send(JSON.stringify({ hello: location.host || "page" }));
      for (const s of bridge.queue.splice(0)) ws.send(s);
      sendSnapshot();
    };
    ws.onmessage = (ev) => console.log("[native-bridge]", ev.data);
    ws.onclose = () => { if (!bridge.closed) setTimeout(connect, 2000); };
    ws.onerror = () => {};
  }

  // --- what to forward ---
  const portOp = (port) => port.op || port.parent; // older cables cores call it parent
  const last = new WeakMap(); // port -> last JSON sent

  function plain(v) {
    if (v === null || v === undefined) return null;
    const t = typeof v;
    if (t === "number" || t === "string" || t === "boolean") return v;
    if (Array.isArray(v) || ArrayBuffer.isView(v)) {
      const a = Array.from(v);
      return a.every((x) => typeof x === "number" || typeof x === "string") ? a : undefined;
    }
    return undefined; // objects, textures: not forwarded
  }

  function wanted(port) {
    const op = portOp(port);
    if (!op || !op.objName || op.patch !== bridge.patch()) return false;
    if (bridge.mode === "vars") return false;
    if (op.objName.startsWith("Ops.Sidebar.")) return port.direction === DIR_OUT;
    if (bridge.mode !== "all") return false;
    return port.direction !== DIR_OUT && !(port.isLinked && port.isLinked());
  }

  function forward(port) {
    if (bridge.closed || !wanted(port)) return;
    const v = plain(port.value);
    if (v === undefined) return;
    const s = JSON.stringify(v);
    if (last.get(port) === s) return;
    last.set(port, s);
    bridge.set(portOp(port).id, port.name, v);
  }

  // --- patch variables: a listener on every variable (re-scanned when variables are added) ---
  const watchedVars = new WeakSet();
  function watchVars() {
    const p = bridge.patch();
    if (!p || !p.getVars) return;
    const vars = p.getVars() || {};
    for (const name of Object.keys(vars)) {
      const v = vars[name];
      if (!v || watchedVars.has(v)) continue;
      watchedVars.add(v);
      const cb = (val) => {
        const x = plain(val === undefined && v.getValue ? v.getValue() : val);
        if (!bridge.closed && x !== undefined) bridge.setVar(name, x);
      };
      if (typeof v.on === "function") v.on("change", cb); // current cores (Events)
      else if (typeof v.addListener === "function") v.addListener(cb); // older cores
    }
  }
  const varScan = setInterval(() => { if (bridge.closed) clearInterval(varScan); else watchVars(); }, 1000);

  // the current sidebar values and variables, so the native side starts where the page is
  function sendSnapshot() {
    const p = bridge.patch();
    if (!p) return;
    watchVars();
    const vars = (p.getVars && p.getVars()) || {};
    for (const name of Object.keys(vars)) {
      const x = plain(vars[name] && vars[name].getValue ? vars[name].getValue() : undefined);
      if (x !== undefined) bridge.setVar(name, x);
    }
    if (bridge.mode === "vars") return;
    for (const op of p.ops) {
      if (!op.objName || !op.objName.startsWith("Ops.Sidebar.")) continue;
      for (const port of op.portsOut) {
        if (port.type === TYPE_TRIGGER) continue;
        const v = plain(port.value);
        if (v !== undefined) { last.set(port, JSON.stringify(v)); bridge.set(op.id, port.name, v); }
      }
    }
  }

  // --- hooks on CABLES.Port ---
  const P = window.CABLES && CABLES.Port && CABLES.Port.prototype;
  if (!P) {
    console.warn("[native-bridge] CABLES.Port not found: load this after the cables runtime");
    return;
  }
  const orig = { set: P.set, setValue: P.setValue, trigger: P.trigger };
  P.setValue = function (v) {
    const r = orig.setValue.call(this, v);
    forward(this);
    return r;
  };
  if (orig.set !== orig.setValue) {
    P.set = function (v) {
      const r = orig.set.call(this, v);
      forward(this);
      return r;
    };
  }
  P.trigger = function () {
    const r = orig.trigger.apply(this, arguments);
    const op = portOp(this);
    if (!bridge.closed && bridge.mode !== "vars" && op && op.objName && op.objName.startsWith("Ops.Sidebar.") && this.direction === DIR_OUT && op.patch === bridge.patch()) {
      bridge.trigger(op.id, this.name);
    }
    return r;
  };
  function restore() {
    P.setValue = orig.setValue;
    P.set = orig.set;
    P.trigger = orig.trigger;
  }

  window.NativeBridge = bridge;
  connect();
  if (params.has("nativeBridgePause")) setTimeout(() => bridge.pauseRendering(true), 1000);
  console.log("[native-bridge] forwarding", bridge.mode, "changes to", url);
})();
