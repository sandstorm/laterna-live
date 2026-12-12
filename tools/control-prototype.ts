// A clickable prototype of the switcher's control page: the real player/src/live/control.html with an emulated
// switcher in the page instead of the player behind it, to try the operation without a GPU, a player or a show
// machine (e.g. on an iPad, published as a claude.ai artifact).
//
//   node tools/control-prototype.ts [<show dir>] [<out file>]      (mise r control:prototype)
//
// The page's WebSocket and fetch go to the emulator, which does what live/bus.rs does with the actions (PVW / PGM,
// CUT, AUTO with the rate, FTB, keys armed / on air / AUTO, the patches' controls, presets, setup / layout) and sends
// the state the switcher sends (web.rs). Patches, groups and MEs come from the show folder: show.json, the group
// folders, each patch's controls as the player derives them (content.rs: patch variables, then CustomShader uniforms
// with their "// range a b" / "// hidden" / "// color" comments; isf: INPUTS). Costs and frame timing are made up.
// An extra panel under the page draws what the outputs would show (the MEs' PVW / PGM and their routed feeds),
// with stand-in pictures: lower thirds with the typed texts, tixy-like dot grids, colours from the controls.
// The output has no <html>/<head>/<body> wrapper (claude.ai artifacts add their own); browsers open it as it is.
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = new URL("..", import.meta.url).pathname;
const showDir = process.argv[2] || join(root, "shows/neoscon-live");
const outFile = process.argv[3] || join(root, "out/control-prototype.html");

type Json = any;
interface Param { name: string; label: string; kind: string; default: Json; min?: Json; max?: Json; values?: number[]; labels?: string[] }

// ---- the show ----------------------------------------------------------------------------------------------------

const show: Json = JSON.parse(readFileSync(join(showDir, "show.json"), "utf8"));
const mes = (show.mes ?? show.buses).map((m: Json) => ({ name: m.name ?? m.folder, size: [m.width ?? 1920, m.height ?? 1080], keys: m.keys ?? 2, window: !!m.window }));
let groups: { name: string; folder: string; restart: boolean | null }[] = (show.groups ?? []).map((g: Json) => ({ name: g.name ?? g.folder, folder: g.folder, restart: g.restart ?? null }));
if (!groups.length) groups = (show.mes ?? show.buses).filter((m: Json) => m.folder).map((m: Json) => ({ name: m.folder, folder: m.folder, restart: null }));
const outputs = [
  ...(show.outputs ?? []),
  ...mes.filter((m: Json) => m.window).map((m: Json) => ({ window: true, me: m.name, feed: "program" })),
].map((o: Json) => ({ me: o.me ?? mes[0].name, feed: o.feed ?? "program", what: o.decklink ? `DeckLink ${o.decklink}` : o.syphon ? `Syphon ${o.syphon}` : o.window ? "HDMI window" : "output" }));

// ---- a patch's controls, as the player derives them ---------------------------------------------------------------

const SWITCHER_VARS = ["onAir", "outSeconds"];

function parseUniforms(src: string) {
  const out: { ty: string; name: string; range: [number, number] | null; hidden: boolean; color: boolean }[] = [];
  for (const line of src.split("\n")) {
    const at = line.indexOf("//");
    const code = at < 0 ? line : line.slice(0, at);
    const words = (at < 0 ? "" : line.slice(at + 2)).trim().toLowerCase().split(/\s+/);
    let range: [number, number] | null = null, hidden = false, color = false;
    for (let i = 0; i < words.length; i++) {
      if (words[i] === "range") { const a = parseFloat(words[i + 1]), b = parseFloat(words[i + 2]); range = Number.isFinite(a) && Number.isFinite(b) ? [a, b] : null; i += 2; }
      else if (words[i] === "hidden") hidden = true;
      else if (words[i] === "color" || words[i] === "colour") color = true;
    }
    for (const stmt of code.split(";")) {
      const w = stmt.trim().split(/\s+/);
      if (w.length < 3 || (w[0] !== "UNI" && w[0] !== "uniform")) continue;
      for (const n of w.slice(2).join("").split(",").filter((n) => n && !n.includes("["))) out.push({ ty: w[1], name: n, range, hidden, color });
    }
  }
  return out;
}

function cablesParams(p: Json): Param[] {
  const out: Param[] = [];
  // patch variables (sorted by name, as the engine lists them)
  const vars = new Map<string, Json>();
  for (const o of p.ops) {
    if (!/^Ops\.Vars\.VarSet/.test(o.objName)) continue;
    const port = (n: string) => (o.portsIn ?? []).find((x: Json) => x.name === n)?.value;
    const name = port("Variable");
    if (typeof name === "string" && name && !vars.has(name)) vars.set(name, port("Value"));
  }
  for (const name of [...vars.keys()].sort()) {
    if (name.startsWith("_") || SWITCHER_VARS.includes(name)) continue;
    const v = vars.get(name);
    if (typeof v === "number") out.push({ name, label: name, kind: "float", default: v, min: null, max: null });
    else if (typeof v === "boolean") out.push({ name, label: name, kind: "bool", default: v });
    else if (typeof v === "string") out.push({ name, label: name, kind: "text", default: v });
  }
  // CustomShader uniforms that nothing drives
  for (const o of p.ops.filter((o: Json) => o.objName === "Ops.Gl.Shader.CustomShader_v2")) {
    const ports = new Map<string, Json>((o.portsIn ?? []).map((x: Json) => [x.name, x]));
    const code = (n: string) => String(ports.get(n)?.value ?? "");
    const seen = new Set<string>();
    for (const u of [...parseUniforms(code("Vertex Code")), ...parseUniforms(code("Fragment Code"))]) {
      if (u.hidden || u.name.startsWith("_") || seen.has(u.name)) continue;
      seen.add(u.name);
      const comps = ({ vec2: ["X", "Y"], vec3: ["X", "Y", "Z"], vec4: ["X", "Y", "Z", "W"] } as Record<string, string[]>)[u.ty] ?? [""];
      const names = comps.map((c) => (c ? `${u.name} ${c}` : u.name));
      // linked ports (time, resolution, textures) are the patch's own
      if (names.some((n) => (ports.get(n)?.links ?? []).length)) continue;
      const num = (n: string) => { const v = ports.get(n)?.value; return typeof v === "number" ? v : typeof v === "boolean" ? +v : 0; };
      const looksColor = u.color || u.name.toLowerCase().includes("col");
      const name = `shader/${u.name}`;
      if (out.some((q) => q.name === name)) continue;
      if (u.ty === "float" || u.ty === "int") out.push({ name, label: u.name, kind: "float", default: num(names[0]), min: u.range?.[0] ?? null, max: u.range?.[1] ?? null });
      else if (u.ty === "bool") out.push({ name, label: u.name, kind: "bool", default: num(names[0]) !== 0 });
      else if (u.ty === "vec2") out.push({ name, label: u.name, kind: "point", default: [num(names[0]), num(names[1])], min: u.range ? [u.range[0], u.range[0]] : null, max: u.range ? [u.range[1], u.range[1]] : null });
      else if ((u.ty === "vec3" || u.ty === "vec4") && looksColor) out.push({ name, label: u.name, kind: "color", default: [num(names[0]), num(names[1]), num(names[2]), u.ty === "vec4" ? num(names[3]) : 1] });
    }
  }
  return out;
}

function isfParams(src: string): Param[] {
  const m = src.match(/\/\*([\s\S]*?)\*\//);
  if (!m) return [];
  const doc = JSON.parse(m[1]);
  const out: Param[] = [];
  for (const i of doc.INPUTS ?? []) {
    const p: Param = { name: i.NAME, label: i.LABEL ?? i.NAME, kind: "", default: null };
    switch (i.TYPE) {
      case "event": p.kind = "event"; p.default = false; break;
      case "bool": p.kind = "bool"; p.default = !!i.DEFAULT; break;
      case "long": p.kind = "choice"; p.values = i.VALUES; p.labels = i.LABELS?.length === i.VALUES?.length ? i.LABELS : (i.VALUES ?? []).map(String); p.default = i.DEFAULT ?? i.VALUES?.[0]; break;
      case "float": p.kind = "float"; p.min = i.MIN ?? 0; p.max = i.MAX ?? 1; p.default = i.DEFAULT ?? 0; break;
      case "point2D": p.kind = "point"; p.min = i.MIN ?? null; p.max = i.MAX ?? null; p.default = i.DEFAULT ?? [0, 0]; break;
      case "color": p.kind = "color"; p.default = i.DEFAULT ?? [0, 0, 0, 1]; break;
      default: continue; // image, audio, audioFFT
    }
    out.push(p);
  }
  return out;
}

const entries: Json[] = [];
groups.forEach((g, gi) => {
  const dir = join(showDir, g.folder);
  for (const name of readdirSync(dir).sort()) {
    const d = join(dir, name);
    if (!statSync(d).isDirectory()) continue;
    const files = readdirSync(d);
    let kind = "", params: Param[] = [];
    if (files.includes("patch.json")) { kind = "cables"; params = cablesParams(JSON.parse(readFileSync(join(d, "patch.json"), "utf8"))); }
    else if (files.includes("image.glsl")) kind = "shadertoy";
    else if (files.some((f) => f.endsWith(".fs"))) { kind = "isf"; params = isfParams(readFileSync(join(d, files.find((f) => f.endsWith(".fs"))!), "utf8")); }
    else continue;
    entries.push({ id: `${g.folder}/${name}`, name, group: gi, kind, params });
  }
});

const data = { name: show.name ?? showDir.split("/").filter(Boolean).pop(), mes, groups, entries, outputs };

// ---- the page ----------------------------------------------------------------------------------------------------

let page = readFileSync(join(root, "player/src/live/control.html"), "utf8");
const style = page.match(/<style>[\s\S]*?<\/style>/)![0];
const body = page.match(/<body>([\s\S]*)<\/body>/)![1];
// the page talks to the emulator: its socket, fetch and PIN cookie are rewritten (no browser globals replaced)
const rewrites: [RegExp, string][] = [
  [/const WS_PORT = __WS_PORT__;/g, "const WS_PORT = 0; // the prototype's socket is emulated"],
  [/new WebSocket\(/g, "new window.__emu.WebSocket("],
  [/(?<![.\w])fetch\(/g, "window.__emu.fetch("],
  [/document\.cookie/g, '""'],
];
let main = body;
for (const [re, to] of rewrites) {
  if (!re.test(main)) throw new Error(`control.html: no ${re}`);
  main = main.replace(re, to);
}
const at = main.indexOf("<script>");

const EMULATOR = String.raw`
<style>
:root { color-scheme: dark; }
.proto { margin-top: 16px; background: var(--panel); border-radius: 10px; padding: 10px 12px; border-top: 3px solid #4a8cff; }
.proto .phead { display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
.proto .phead b { font-size: 14px; }
.proto .phead span { color: var(--dim); font-size: 12px; flex: 1; min-width: 200px; }
.proto .phead button { height: 30px; padding: 0 10px; font-size: 12px; }
.proto .me { margin-top: 10px; }
.proto .me h4 { margin: 0 0 6px; font-size: 12px; letter-spacing: .08em; color: var(--dim); }
.proto .mons { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 240px), 1fr)); gap: 8px; }
.proto figure { margin: 0; min-width: 0; }
.proto canvas { width: 100%; display: block; border-radius: 4px; background: #000; border: 2px solid #333; }
.proto canvas.pgm { border-color: var(--red); }
.proto canvas.pvw { border-color: var(--green); }
.proto figcaption { font-size: 11px; color: var(--dim); margin-top: 3px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.protobar { background: #1d2a44; color: #cfe0ff; font-size: 12px; padding: 6px 10px; border-radius: 6px; margin-bottom: 10px; }
</style>
<div class="protobar" id="protobar">Prototype: the real control page with an emulated switcher in this page. No player runs; what the outputs would show is drawn below the log with stand-in pictures. Your setup, controls and presets stay in this browser.</div>
<script>
// a script error shows in the banner (the prototype runs in other people's browsers, without a console at hand)
(() => {
  const shown = new Set();
  const show = (msg) => {
    if (shown.has(msg) || shown.size > 5) return;
    shown.add(msg);
    const bar = document.getElementById("protobar");
    if (!bar) return;
    const p = document.createElement("div");
    p.style.cssText = "color:#ffb4a8;margin-top:4px;font-family:ui-monospace,monospace";
    p.textContent = "script error: " + msg;
    bar.append(p);
  };
  window.addEventListener("error", (e) => show(e.message + (e.lineno ? " (line " + e.lineno + ")" : "")));
  window.addEventListener("unhandledrejection", (e) => show(String(e.reason)));
})();
</script>
<script>
"use strict";
(() => {
const SHOW = __DATA__;
const STORE = "cn-proto-v1";
const now = () => performance.now() / 1000;
const hash = (s) => { let h = 2166136261; for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return ((h >>> 0) % 100000) / 100000; };
const keyByName = (n) => { let s = n.replace(/^\d+/, ""); if (s.length < n.length && s.startsWith("-")) s = s.slice(1); s = s.toLowerCase(); return s.startsWith("key-") || s.startsWith("lt-"); };
const byId = new Map(SHOW.entries.map((e) => [e.id, e]));
const nameOf = (id) => byId.get(id)?.name ?? "black";

let saved = {};
try { saved = JSON.parse(localStorage.getItem(STORE) || "{}") || {}; } catch (e) {}
const sw = {
  layout: saved.layout ?? {}, values: saved.values ?? {}, presets: saved.presets ?? {}, known: new Set(saved.known ?? []),
  active: 0, reloadPgm: true, onTop: false, log: [], dirty: false,
  buses: SHOW.mes.map((m) => ({
    name: m.name, size: m.size, pvw: null, held: false, pgm: null, mix: null, mixStart: 0, rate: 1, ftb: 0, ftbOn: false,
    demo: false, demoNext: 0, demoPhase: 0, loading: [],
    dsks: Array.from({ length: m.keys }, () => ({ src: null, on: false, level: 0, tie: false, rate: 1, fade: null, since: 0 })),
  })),
};
function persist() { sw.dirty = true; }
setInterval(() => {
  if (!sw.dirty) return;
  sw.dirty = false;
  try { localStorage.setItem(STORE, JSON.stringify({ layout: sw.layout, values: sw.values, presets: sw.presets, known: [...sw.known] })); } catch (e) {}
}, 1000);
function say(b, s) { sw.log.push((b ? b.name + ": " : "") + s); if (sw.log.length > 200) sw.log.shift(); }
say(null, "prototype: emulated switcher, show " + SHOW.name + " (" + SHOW.entries.length + " patches, MEs " + SHOW.mes.map((m) => m.name + " " + m.size.join("×")).join(", ") + ")");

const restartOf = (e) => (e.id in (sw.layout.restart ?? {}) ? sw.layout.restart[e.id] : SHOW.groups[e.group]?.restart ?? keyByName(e.name));
const valuesOf = (e) => { const v = {}; for (const p of e.params) v[p.name] = p.default; return Object.assign(v, sw.values[e.id] ?? {}); };

// ---- the MEs (live/bus.rs) --------------------------------------------------------------------------------------
// loading takes a moment, like a patch's first frame
function load(b, id, done) {
  if (b.loading.some((l) => l.id === id && l.done === done)) return;
  b.loading.push({ id, due: now() + 0.25 + 0.5 * hash(id), done });
}
function cue(b, id) {
  if (b.mix != null) return say(b, "AUTO in progress: cue after the transition");
  if (id === b.pgm) return say(b, nameOf(id) + " is on air");
  load(b, id, () => { b.pvw = id; b.held = restartOf(byId.get(id)); });
}
function program(b, id) {
  if (b.mix != null) return say(b, "AUTO in progress");
  load(b, id, () => { b.pgm = id; say(b, "on air: " + nameOf(id)); });
}
function swap(b) {
  [b.pgm, b.pvw] = [b.pvw, b.pgm];
  b.held = false;
  b.mix = null;
  say(b, "on air: " + nameOf(b.pgm) + " (preview: " + nameOf(b.pvw) + ")");
}
const tied = (b) => b.dsks.some((d) => d.tie);
function keyCut(d) { d.fade = null; d.on = !d.on; d.level = d.on ? 1 : 0; if (d.on) d.since = now(); }
function keyAuto(d, secs) {
  if (secs <= 0) return keyCut(d);
  d.on = !d.on;
  if (d.on && d.level === 0) d.since = now();
  d.fade = { t0: now(), from: d.level, to: d.on ? 1 : 0, secs };
}
function cutTied(b) { for (const d of b.dsks.filter((d) => d.tie)) { keyCut(d); d.tie = false; } }

function act(body) {
  const b = sw.buses[body.bus ?? sw.active] ?? sw.buses[0];
  const id = body.id ?? SHOW.entries[body.index]?.id;
  const k = body.dsk;
  const d = b.dsks[k];
  switch (body.action) {
    case "bus": sw.active = Math.min(body.bus ?? 0, sw.buses.length - 1); break;
    case "cue": if (id) cue(b, id); break;
    case "program": if (id) program(b, id); break;
    case "cut":
      if (b.mix != null) { say(b, "CUT"); for (const d of b.dsks.filter((d) => d.tie && d.fade)) { d.fade = null; d.level = d.on ? 1 : 0; d.tie = false; } swap(b); }
      else if (b.pvw || tied(b)) { say(b, "CUT"); cutTied(b); if (b.pvw) swap(b); }
      break;
    case "auto":
      if (b.mix == null && (b.pvw || tied(b))) {
        if (b.rate <= 0) { cutTied(b); if (b.pvw) swap(b); break; }
        say(b, "AUTO " + b.rate.toFixed(2) + " s");
        for (const d of b.dsks.filter((d) => d.tie)) keyAuto(d, b.rate);
        if (b.pvw) { b.mix = 0; b.mixStart = now(); } else b.dsks.forEach((d) => { d.tie = false; });
      }
      break;
    case "dskarm":
      if (!d || !id) break;
      if (d.src === id || b.loading.some((l) => l.id === id && l.key === k)) d.tie = !d.tie;
      else { const l = { id, due: now() + 0.3, key: k, done: () => { d.src = id; } }; b.loading.push(l); d.tie = true; }
      break;
    case "dskauto":
      if (d && !d.fade && d.src) { keyAuto(d, d.rate); d.tie = false; say(b, "KEY " + (k + 1) + " AUTO " + d.rate.toFixed(2) + " s (" + (d.on ? "on" : "off") + ")"); }
      break;
    case "dskrate+": if (d) d.rate = Math.min(10, d.rate + 0.25); break;
    case "dskrate-": if (d) d.rate = Math.max(0, d.rate - 0.25); break;
    case "ftb": b.ftbOn = !b.ftbOn; say(b, b.ftbOn ? "FTB: to black" : "FTB: back"); break;
    case "rate+": b.rate = Math.min(10, b.rate + 0.25); break;
    case "rate-": b.rate = Math.max(0, b.rate - 0.25); break;
    case "demo": b.demo = !b.demo; b.demoNext = now() + 0.5; say(b, b.demo ? "demo on" : "demo off"); break;
    case "reloadpgm": sw.reloadPgm = !sw.reloadPgm; break;
    case "ontop": sw.onTop = !sw.onTop; break;
    case "output": say(b, "output window: not in the prototype"); break;
    case "fullscreen": say(b, "fullscreen: not in the prototype"); break;
    case "rescan": say(b, SHOW.entries.length + " patches"); break;
    default: return { ok: false, error: "unknown action" };
  }
  return null;
}

function message(m) {
  if (m.act) return act(m.act);
  if (m.layout) { sw.layout = m.layout; persist(); return null; }
  const e = byId.get(m.param?.id ?? m.preset?.id ?? m.reset ?? m.randomize);
  if (!e) return { ok: false, error: "unknown message" };
  if (m.param) {
    const p = e.params.find((q) => q.name === m.param.name);
    if (p?.kind === "event") { say(null, e.name + ": " + p.label + " fired"); return null; }
    (sw.values[e.id] ??= {})[m.param.name] = m.param.value;
  } else if (m.preset) {
    const slots = (sw.presets[e.id] ??= Array(8).fill(null));
    if (m.preset.op === "store") { slots[m.preset.slot - 1] = { ...valuesOf(e) }; say(null, e.name + ": preset " + m.preset.slot + " stored"); }
    else if (slots[m.preset.slot - 1]) { sw.values[e.id] = { ...slots[m.preset.slot - 1] }; say(null, e.name + ": preset " + m.preset.slot); }
  } else if (m.reset) sw.values[e.id] = {};
  else if (m.randomize) {
    const v = (sw.values[e.id] ??= {});
    for (const p of e.params) {
      if (p.kind === "float" && p.min != null && p.max != null) v[p.name] = p.min + Math.random() * (p.max - p.min);
      else if (p.kind === "color") v[p.name] = [Math.random(), Math.random(), Math.random(), 1];
      else if (p.kind === "point" && p.min && p.max) v[p.name] = [0, 1].map((i) => p.min[i] + Math.random() * (p.max[i] - p.min[i]));
    }
  }
  persist();
  return null;
}

// the frame loop of every ME: loading, AUTO, key fades, FTB, demo
function step() {
  const t = now();
  for (const b of sw.buses) {
    for (const l of b.loading.filter((l) => l.due <= t)) { b.loading.splice(b.loading.indexOf(l), 1); sw.known.add(l.id); persist(); l.done(); }
    if (b.mix != null) {
      b.mix = Math.min(1, (t - b.mixStart) / b.rate);
      if (b.mix >= 1) { b.dsks.forEach((d) => { if (d.tie) d.tie = false; }); swap(b); }
    }
    for (const d of b.dsks) {
      if (!d.fade) continue;
      const x = Math.min(1, (t - d.fade.t0) / d.fade.secs);
      d.level = d.fade.from + (d.fade.to - d.fade.from) * x;
      if (x >= 1) d.fade = null;
    }
    const target = b.ftbOn ? 1 : 0;
    if (b.ftb !== target) b.ftb = target > b.ftb ? Math.min(1, b.ftb + 0.05 / Math.max(0.05, b.rate)) : Math.max(0, b.ftb - 0.05 / Math.max(0.05, b.rate));
    // demo: cue a scene of this ME's visible ones, then AUTO
    if (b.demo && t >= b.demoNext && b.mix == null) {
      if (b.demoPhase === 0) {
        const pool = SHOW.entries.filter((e) => !keyByName(e.name) && e.id !== b.pgm);
        const e = pool[Math.floor(Math.random() * pool.length)];
        if (e) cue(b, e.id);
        b.demoPhase = 1; b.demoNext = t + 1.5;
      } else { act({ bus: sw.buses.indexOf(b), action: "auto" }); b.demoPhase = 0; b.demoNext = t + b.rate + 2.5; }
    }
  }
}

// ---- the state the switcher sends (web.rs) ----------------------------------------------------------------------
const HEAVY = { marble: 8.5, flow: 5.2, bokeh: 4.1, aurora: 3.2, rays: 2.4, horizon: 1.6, smoke: 6.5, video: 2.2, audio: 1.4, tixy: 0.4, fractal: 3.8, glass: 4.6, sun: 1.2, intro: 1.8, thousands: 5.5 };
function cost(e, live, b) {
  if (!live) return null;
  const h = hash(e.id), t = now();
  const heavy = Object.entries(HEAVY).find(([k]) => e.name.includes(k))?.[1] ?? 1 + 2 * h;
  const cap = sw.layout.cap?.[e.id], div = sw.layout.scale?.[e.id]?.div ?? 1;
  const px = b ? (b.size[0] * b.size[1]) / (1920 * 1080) : 1;
  const ms = (e.kind === "cables" ? 0.35 + 1.8 * h : 0.12 + 0.2 * h) * (1 + 0.15 * Math.sin(t * 1.7 + h * 9));
  const gpuMs = (heavy * Math.max(0.15, px)) / (div * div) * (1 + 0.1 * Math.sin(t * 2.3 + h * 5));
  return { ms, maxMs: ms * 1.7, turnMs: 0.2 + 0.3 * h, fps: cap ? cap.fps : 50 - (Math.sin(t + h) > 0.97 ? 1 : 0), gpuMs, live: true };
}
const running = (b) => [b.pvw, b.pgm, ...b.dsks.map((d) => d.src)].filter(Boolean);
function timing(b) {
  const costs = [...new Set(running(b))].map((id) => cost(byId.get(id), true, b));
  const sources = costs.reduce((a, c) => a + c.ms, 0), gpu = costs.reduce((a, c) => a + c.gpuMs, 0);
  const outs = SHOW.outputs.filter((o) => o.me === b.name).length;
  const st = { clock: 0, "gpu turn": 0.25, commands: 0.08, sources, mix: 0.35 + 0.1 * b.dsks.length, outputs: 0.6 * outs, window: 0, multiview: sw.buses.indexOf(b) === sw.active ? 0.7 : 0, pace: 0 };
  const gpus = { sources: gpu, mix: 0.4, outputs: 0.5 * outs, multiview: 0.6 };
  const stages = Object.entries(st).map(([name, mean]) => ({ name, idle: name === "clock" || name === "pace", mean, worst: mean * 1.6, gpu: gpus[name] ?? null }));
  const work = stages.filter((s) => !s.idle).reduce((a, s) => a + s.mean, 0);
  return { fps: 50, late: 0, worstMs: 20, periodMs: 20, work, worstWork: work * 1.4, gpu: gpu + 1.5, stages };
}
function state() {
  const live = new Map();
  sw.buses.forEach((b) => running(b).forEach((id) => live.set(id, b)));
  return {
    groups: SHOW.groups.map((g) => ({ name: g.name, restart: g.restart })),
    entries: SHOW.entries.map((e) => {
      const known = e.kind !== "cables" || sw.known.has(e.id);
      return {
        id: e.id, name: e.name, group: e.group, keyByName: keyByName(e.name), restart: restartOf(e), cost: cost(e, live.has(e.id), live.get(e.id)),
        note: null, kind: e.kind, params: known ? e.params : [], values: sw.values[e.id] ?? {}, presets: sw.presets[e.id] ?? Array(8).fill(null),
        paramsKnown: known, edit: null, thumb: null,
      };
    }),
    layout: sw.layout,
    buses: sw.buses.map((b) => {
      const t = timing(b);
      return {
        name: b.name, size: b.size, sel: 0,
        pgm: b.pgm ? { name: b.pgm, ms: 0 } : null, pvw: b.pvw ? { name: b.pvw, ms: 0, held: b.held } : null,
        mix: b.mix, rate: b.rate, ftb: b.ftb, ftbOn: b.ftbOn, demo: b.demo, fps: 50, error: null, late: 0, worstMs: t.worstWork,
        loading: b.loading.map((l) => l.id), timing: t,
        dsks: b.dsks.map((d) => ({ src: d.src, on: d.on, level: d.level, tie: d.tie, rate: d.rate })),
      };
    }),
    active: sw.active, log: sw.log.slice(-60), editor: false, reloadPgm: sw.reloadPgm, onTop: sw.onTop, multiview: true,
  };
}

// ---- the transport: the page's WebSocket and fetch, answered here -------------------------------------------------
const sockets = new Set();
const push = () => { const s = JSON.stringify(state()); for (const so of sockets) so.onmessage?.({ data: s }); };
class EmulatedSocket {
  constructor() { this.readyState = 0; setTimeout(() => { this.readyState = 1; sockets.add(this); this.onopen?.(); push(); }, 30); }
  send(text) { const r = message(JSON.parse(text)); if (r) this.onmessage?.({ data: JSON.stringify(r) }); push(); }
  close() { sockets.delete(this); }
}
// the page's calls are rewritten to these (the generator), so nothing depends on replacing the browser's globals,
// which a sandboxed frame may not allow
const reply = (v, status = 200) => Promise.resolve({ ok: status === 200, status, json: () => Promise.resolve(v), text: () => Promise.resolve(JSON.stringify(v)) });
setInterval(() => { try { step(); push(); } catch (e) { console.error(e); } }, 50);
window.__emu = { WebSocket: EmulatedSocket, fetch: (url, opt) => {
  const u = String(url);
  if (u.startsWith("/api/state")) return reply(state());
  const body = opt?.body ? JSON.parse(opt.body) : {};
  if (u === "/api/act") return reply(act(body) ?? { ok: true });
  if (u === "/api/message") return reply(message(body) ?? { ok: true });
  if (u === "/api/layout") return reply(message({ layout: body.layout }) ?? { ok: true });
  return reply(null, 404);
} };

// links to the switcher's other pages: not here
document.querySelectorAll('a[href="/outputs"], a[href^="/edit"]').forEach((a) => {
  a.removeAttribute("target");
  a.onclick = (ev) => { ev.preventDefault(); say(null, "the " + a.textContent.trim() + " page is not part of the prototype"); push(); };
});

// ---- what the outputs would show (stand-in pictures) ------------------------------------------------------------
const panel = document.createElement("div");
panel.className = "proto";
panel.innerHTML = '<div class="phead"><b>Emulated multiview</b><span>Stand-in pictures, not the patches: what each ME has on PVW and PGM, and what its outputs get (show.json routes). Lower thirds show the texts typed in SEL.</span><button id="protoreset">reset prototype</button></div>';
document.getElementById("log").before(panel);
document.getElementById("protoreset").onclick = () => { try { localStorage.removeItem(STORE); localStorage.removeItem("cn-sel"); } catch (e) {} location.reload(); };
const mons = [];
sw.buses.forEach((b) => {
  const box = document.createElement("div");
  box.className = "me";
  box.innerHTML = "<h4>" + b.name + " · " + b.size.join("×") + "</h4>";
  const grid = document.createElement("div");
  grid.className = "mons";
  const feeds = [{ feed: "pvw", cap: "PVW" }, { feed: "program", cap: "PGM" }, ...SHOW.outputs.filter((o) => o.me === b.name).map((o) => ({ feed: o.feed, cap: o.what + " · " + o.feed }))];
  for (const f of feeds) {
    const fig = document.createElement("figure");
    const c = document.createElement("canvas");
    c.className = f.feed === "pvw" ? "pvw" : f.feed === "program" ? "pgm" : "";
    c.width = 480; c.height = Math.round((480 * b.size[1]) / b.size[0]);
    const cap = document.createElement("figcaption");
    fig.append(c, cap);
    grid.append(fig);
    mons.push({ b, f, c, cap, ctx: c.getContext("2d") });
  }
  box.append(grid);
  panel.append(box);
});

const rgb = (c, a = 1) => "rgba(" + Math.round((c?.[0] ?? 0) * 255) + "," + Math.round((c?.[1] ?? 0) * 255) + "," + Math.round((c?.[2] ?? 0) * 255) + "," + a + ")";
const hsl = (h, s, l) => "hsl(" + Math.round(h * 360) + "," + s + "%," + l + "%)";
function speedOf(v) {
  for (const [k, x] of Object.entries(v)) if (/bpm/i.test(k) && typeof x === "number") return x / 120;
  for (const [k, x] of Object.entries(v)) if (/speed/i.test(k) && typeof x === "number") return 0.3 + x * 3;
  return 1;
}
function drawScene(ctx, w, h, e, t) {
  const v = valuesOf(e), r = hash(e.id), sp = speedOf(v), n = e.name.toLowerCase();
  const cols = e.params.filter((p) => p.kind === "color").map((p) => v[p.name]).filter(Array.isArray);
  if (n.includes("tixy")) {
    // a tixy-like dot grid: size and sign of f(t, i, x, y)
    ctx.fillStyle = "#000"; ctx.fillRect(0, 0, w, h);
    const nx = 48, ny = Math.max(8, Math.round((48 * h) / w)), cw = w / nx, ch = h / ny, f = Math.floor(r * 5);
    for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++) {
      const tt = t * sp, i = y * nx + x;
      const val = [Math.sin(tt + i * 0.05), Math.sin(tt * 2 - Math.hypot(x - nx / 2, y - ny / 2) * 0.4), Math.sin(y / 3 + tt) * Math.cos(x / 5 - tt), Math.tan(tt + x / 9) / 4, Math.sin(tt * 3 + x * y * 0.01)][f];
      const rad = Math.min(1, Math.abs(val)) * Math.min(cw, ch) * 0.45;
      if (rad < 0.4) continue;
      ctx.fillStyle = val > 0 ? "#fff" : "#f24";
      ctx.beginPath(); ctx.arc((x + 0.5) * cw, (y + 0.5) * ch, rad, 0, 6.283); ctx.fill();
    }
    return;
  }
  const a = cols[0] ? rgb(cols[0]) : hsl(r, 55, 18), bcol = cols[1] ? rgb(cols[1]) : hsl((r + 0.15) % 1, 60, 35);
  const g = ctx.createLinearGradient(0, 0, w, h);
  g.addColorStop(0, a); g.addColorStop(1, bcol);
  ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
  if (n.includes("audio")) {
    const bars = 32;
    for (let i = 0; i < bars; i++) {
      const y = (0.2 + 0.7 * Math.abs(Math.sin(t * 3 * sp + i * 0.7 + r * 9) * Math.cos(t * 1.3 + i * 0.3))) * h;
      ctx.fillStyle = hsl((r + i / bars / 3) % 1, 80, 60);
      ctx.fillRect((i * w) / bars + 1, h - y, w / bars - 2, y);
    }
    return;
  }
  // soft moving lights in the patch's colours
  for (let k = 0; k < 4; k++) {
    const c = cols[(k + 2) % Math.max(1, cols.length)];
    const x = w * (0.5 + 0.38 * Math.sin(t * 0.3 * sp + k * 1.9 + r * 7)), y = h * (0.5 + 0.35 * Math.cos(t * 0.23 * sp + k * 2.7 + r * 3));
    const rg = ctx.createRadialGradient(x, y, 0, x, y, Math.max(w, h) * 0.35);
    rg.addColorStop(0, c ? rgb(c, 0.55) : hsl((r + k * 0.12) % 1, 70, 60).replace("hsl", "hsla").replace(")", ",0.45)"));
    rg.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = rg; ctx.fillRect(0, 0, w, h);
  }
}
function drawKey(ctx, w, h, e, t, since, level) {
  const v = valuesOf(e), n = e.name.toLowerCase().replace(/^\d+-/, ""), u = h / 1080;
  ctx.save();
  ctx.globalAlpha = level;
  if (n.startsWith("lt-")) {
    // a lower third: the bar wipes in, then the texts
    const ease = (t0, d) => { const x = Math.min(1, Math.max(0, (t - since - t0) / d)); return 1 - Math.pow(1 - x, 3); };
    const bar = v["shader/bar"] ?? (n.includes("neoscon") ? [0.149, 0.133, 0.294] : [0.08, 0.1, 0.16]);
    const accent = v["shader/accent"] ?? (n.includes("neoscon") ? [0.72, 0.72, 0.77] : [0.85, 0.15, 0.15]);
    const name = String(v.name ?? ""), role = String(v.role ?? "");
    const font = n.includes("neoscon") ? '"Source Code Pro", ui-monospace, Menlo, monospace' : "Arial, Helvetica, sans-serif";
    ctx.font = "bold " + 78 * u + "px " + font; const nw = ctx.measureText(name).width;
    ctx.font = (n.includes("neoscon") ? "bold " : "") + 46 * u + "px " + font; const rw = ctx.measureText(role).width;
    const x0 = 110 * u, y1 = h - 120 * u, bh = 150 * u, pad = 34 * u, bw = Math.max(nw, rw) + 2 * pad;
    ctx.fillStyle = rgb(accent); ctx.fillRect(x0 - 12 * u, y1 - bh * ease(0, 0.35), 12 * u, bh * ease(0, 0.35));
    const wipe = ease(0.2, 0.55);
    ctx.fillStyle = rgb(bar, v["shader/opacity"] ?? 0.92); ctx.fillRect(x0, y1 - bh, bw * wipe, bh);
    ctx.beginPath(); ctx.rect(x0, y1 - bh, bw * wipe, bh); ctx.clip();
    ctx.textBaseline = "alphabetic";
    ctx.globalAlpha = level * ease(0.45, 0.5); ctx.fillStyle = "#fff"; ctx.font = "bold " + 78 * u + "px " + font;
    ctx.fillText(name, x0 + pad - 40 * u * (1 - ease(0.45, 0.5)), y1 - bh + 88 * u);
    ctx.globalAlpha = level * ease(0.65, 0.5); ctx.fillStyle = rgb(accent); ctx.font = (n.includes("neoscon") ? "bold " : "") + 46 * u + "px " + font;
    ctx.fillText(role, x0 + pad - 40 * u * (1 - ease(0.65, 0.5)), y1 - 28 * u);
  } else if (n.startsWith("key-logo")) {
    const label = n.replace("key-logo-", "");
    ctx.font = "bold " + Math.max(10, h * 0.14) + "px system-ui, sans-serif";
    const tw = ctx.measureText(label).width;
    ctx.globalAlpha = level * (v["shader/opacity"] ?? 1);
    ctx.fillStyle = "rgba(255,255,255,.92)"; ctx.fillRect(w - tw - h * 0.12, h * 0.06, tw + h * 0.08, h * 0.2);
    ctx.fillStyle = "#26224b"; ctx.fillText(label, w - tw - h * 0.08, h * 0.21);
  } else if (n.includes("smoke")) {
    for (let k = 0; k < 7; k++) {
      const x = w * (0.5 + 0.4 * Math.sin(t * 0.4 + k * 1.3)), y = h * (0.5 + 0.4 * Math.cos(t * 0.33 + k * 2.1));
      const rg = ctx.createRadialGradient(x, y, 0, x, y, h * 0.5);
      rg.addColorStop(0, "rgba(255,255,255,.35)"); rg.addColorStop(1, "rgba(255,255,255,0)");
      ctx.fillStyle = rg; ctx.fillRect(0, 0, w, h);
    }
  } else {
    const text = e.params.find((p) => p.kind === "text");
    ctx.font = "bold " + Math.max(12, h * 0.18) + "px system-ui, sans-serif";
    ctx.fillStyle = "#fff"; ctx.textAlign = "center";
    ctx.fillText(text ? String(v[text.name]) : e.name.replace(/^\d+-key-/, "").toUpperCase(), w / 2, h * 0.58);
  }
  ctx.restore();
}
let checker = null;
function drawFeed(m, t) {
  const { b, f, c, ctx } = m, w = c.width, h = c.height;
  ctx.clearRect(0, 0, w, h);
  const keysOnly = f.feed === "keys" || f.feed.startsWith("dsk");
  if (keysOnly) {
    checker ??= (() => { const p = document.createElement("canvas"); p.width = p.height = 16; const x = p.getContext("2d"); x.fillStyle = "#2a2a2a"; x.fillRect(0, 0, 16, 16); x.fillStyle = "#3a3a3a"; x.fillRect(0, 0, 8, 8); x.fillRect(8, 8, 8, 8); return ctx.createPattern(p, "repeat"); })();
    ctx.fillStyle = checker; ctx.fillRect(0, 0, w, h);
  } else {
    const main = f.feed === "pvw" ? b.pvw : b.pgm;
    if (main) drawScene(ctx, w, h, byId.get(main), t); else { ctx.fillStyle = "#000"; ctx.fillRect(0, 0, w, h); }
    if (f.feed !== "pvw" && b.mix != null && b.pvw) { ctx.save(); ctx.globalAlpha = b.mix; drawScene(ctx, w, h, byId.get(b.pvw), t); ctx.restore(); }
  }
  const keys = f.feed === "pvw" ? b.dsks.filter((d) => d.tie && !d.on && d.src).map((d) => ({ d, level: 1 })) // preview: armed keys
    : f.feed === "clean" ? [] : b.dsks.map((d, k) => ({ d, k })).filter(({ d, k }) => d.src && d.level > 0 && (f.feed !== "dsk" + (k + 1) ? !f.feed.startsWith("dsk") : true)).map(({ d }) => ({ d, level: d.level }));
  for (const { d, level } of keys) drawKey(ctx, w, h, byId.get(d.src), t, d.since || t, level);
  if (f.feed !== "pvw" && b.ftb > 0) { ctx.fillStyle = "rgba(0,0,0," + b.ftb + ")"; ctx.fillRect(0, 0, w, h); }
  const on = f.feed === "pvw" ? nameOf(b.pvw) : f.feed === "keys" ? b.dsks.filter((d) => d.level > 0).map((d) => nameOf(d.src)).join(" + ") || "no key on" : nameOf(b.pgm);
  const txt = f.cap + " — " + on + (f.feed === "pvw" && b.held ? " (starts on take)" : "");
  if (m.cap.textContent !== txt) m.cap.textContent = txt;
}
function frame() {
  if (!document.hidden) { const t = now(); for (const m of mons) drawFeed(m, t); }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
})();
</script>
`;

const out = [
  `<title>NeosCon Switcher Prototype</title>`,
  style,
  EMULATOR.replace("__DATA__", JSON.stringify(data).replace(/</g, "\\u003c")).replace(/<script>[\s\S]*$/, "").trimEnd(),
  main.slice(0, at),
  EMULATOR.slice(EMULATOR.indexOf("<script>")).replace("__DATA__", JSON.stringify(data).replace(/</g, "\\u003c")),
  main.slice(at),
].join("\n");
mkdirSync(join(outFile, ".."), { recursive: true });
writeFileSync(outFile, out);
console.log(`${outFile}: ${entries.length} patches in ${groups.length} groups, MEs ${mes.map((m: Json) => m.name).join(", ")}, ${(out.length / 1024).toFixed(0)} KB`);
