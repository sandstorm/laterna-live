// The routing: as the show has it (applied) and as it is being edited (draft); what goes to the show and back.
import { $, getJson, post } from "../common.js";
import { copy, key, same, parseDl, dlSpec, FEEDS } from "./model.js";
import { render } from "./board.js";
import { showSetup } from "./wizard.js";

export let info = null;      // from the server
export let applied = [];     // the routing in effect
export let draft = [];       // being edited
export let showFps = { applied: 0, draft: 0 };  // the show's frame rate, likewise
export let sel = null;       // index of the selected output in draft
let status = "";
export let undo = [];        // the routings before the last changes: {routes, fps, what}
let undoing = null;   // what the change on its way takes back
export let sending = false;
let sends = 0;
export function setSel(i) {
  sel = i;
}
export function setStatus(text) {
  status = text;
}
/** what to say once (it is gone after it was shown) */
export function takeStatus() {
  const s = status;
  status = "";
  return s;
}

export const meColor = (name) => `var(--me${Math.max(0, info.mes.findIndex((m) => m.name === name)) % 4})`;
const devName = (id) => info.devices.find((d) => d.id === id)?.name ?? `device ${id} (not found now)`;

/** the HDMI output of an ME that has one but no routing for it (opened at the computer) */
const windowRoute = (me) => ({ window: true, me, feed: "program", ftb: true, on: info.windows[me].open, display: info.windows[me].display });
/** the routing with the HDMI outputs as they are now */
function withWindows(routes) {
  const w = info.windows ?? {};
  const out = routes.map((r) => ({ ...r, on: r.window ? !!w[r.me]?.open : r.on !== false, ...(r.window ? { display: w[r.me]?.display ?? null } : {}) }));
  for (const m of info.mes) if (w[m.name]?.has && !out.some((r) => r.window && r.me === m.name)) out.push(windowRoute(m.name));
  return out;
}
export const displayName = (d) => d === null || d === undefined ? "a window on the main display" : info.displays?.[d] ?? `display ${d} (not connected now)`;

export const downOf = (r) => (info.down ?? []).find((d) => key(d.output) === key(r));

export function title(r) {
  if (r.window) return ["HDMI", `HDMI ${r.me}`, displayName(r.display)];
  if (r.decklink !== undefined) { const d = parseDl(r.decklink); return ["SDI", `DeckLink ${d.dev}`, devName(d.dev)]; }
  if (r.syphon !== undefined) return ["SY", `Syphon “${r.syphon}”`, "for other apps on this Mac"];
  return ["PNG", "PNG frames", r.png];
}

/** which outputs are down, now; the cards again when that changed */
export function refreshDown(force) {
  if (!info || sending) return;
  const before = sends;
  getJson("/api/outputs").then((s) => {
    // (the state from before a change that went out meanwhile)
    if (sending || sends !== before) return;
    const changed = JSON.stringify(s.down) !== JSON.stringify(info.down);
    info.down = s.down;
    info.windows = s.windows;
    // a window opened or closed at the computer meanwhile
    info.displays = s.displays;
    for (const m of info.mes) if (s.windows?.[m.name]?.open && !applied.some((r) => r.window && r.me === m.name)) {
      applied.push(windowRoute(m.name));
      if (!draft.some((r) => r.window && r.me === m.name)) draft.push(windowRoute(m.name));
      force = true;
    }
    for (const a of applied.filter((r) => r.window)) {
      const is = s.windows?.[a.me]?.open ?? false, d = draft.find((r) => key(r) === key(a));
      if (a.on === is) continue;
      if (d && d.on === a.on) d.on = is;
      a.on = is;
      force = true;
    }
    if (s.setup?.running && !$("setup").open) showSetup();
    if (changed || force === true) render();
  }).catch(() => {});
}

export function load() {
  getJson("/api/outputs").then((s) => {
    info = s;
    applied = withWindows(s.routes);
    draft = copy(applied);
    showFps = { applied: s.fps, draft: s.fps };
    undo = [];
    sel = null;
    render();
    if (s.setup?.running) showSetup();
  }).catch(() => { $("msg").textContent = "switcher not reachable"; });
}

/** the show's frame rate; its DeckLink outputs go along where the card has that mode */
export function setFps(fps) {
  showFps.draft = fps;
  for (const r of draft) {
    if (r.decklink === undefined || ownFps(r.me)) continue;
    const d = parseDl(r.decklink), size = d.mode.match(/^(\d+p)[\d.]+$/)?.[1];
    const mode = size && info.devices.find((x) => x.id === d.dev)?.modes?.find((m) => m === size + fps);
    if (mode) r.decklink = dlSpec({ ...d, mode });
  }
  sel = null;
  render();
}
/** the ME's frame rate where it is not the show's */
export const ownFps = (me) => info.show?.mes.find((m) => m.name === me)?.fps ?? null;

export function changes() {
  const out = [];
  if (showFps.draft !== showFps.applied) out.push({ text: `show: ${showFps.applied} → ${showFps.draft} fps`, warn: false });
  const name = (r) => title(r)[1];
  const what = (r) => `${r.me} ${FEEDS.find((f) => f.id === r.feed)?.label ?? r.feed}${r.window ? ` on ${displayName(r.display)}` : ""}${r.ftb ? "" : " (no FTB)"}`;
  const dl = (d) => (d.signal ? `${d.signal} ${d.mode}` : "");
  for (const r of draft) {
    const a = applied.find((x) => key(x) === key(r));
    if (!a) out.push({ text: `${name(r)}: new, shows ${what(r)}`, warn: false });
    else if (a.on !== r.on) out.push({ text: `${name(r)}: ${r.on ? `on, shows ${what(r)}` : "off"}`, warn: !r.on });
    else if (!same(a, r)) {
      const sig = r.decklink !== undefined && a.decklink !== r.decklink ? ` (${dl(parseDl(a.decklink))} → ${dl(parseDl(r.decklink))})` : "";
      out.push({ text: `${name(r)}: ${what(a)} → ${what(r)}${sig}`, warn: false });
    }
  }
  for (const a of applied) if (!draft.some((r) => key(r) === key(a))) out.push({ text: `${name(a)}: removed (stops sending)`, warn: false });
  // an ME whose set of DeckLink outputs changes reopens all of them (they start together, in sync)
  const set = (rs, me) => rs.filter((r) => r.me === me && r.on && r.decklink !== undefined).map((r) => r.decklink).sort().join("|");
  for (const m of info.mes) {
    if (set(applied, m.name) !== set(draft, m.name) && set(applied, m.name) !== "")
      out.push({ text: `the DeckLink outputs of ${m.name} restart: black for about a second`, warn: true });
  }
  return out;
}

/** what this output showed before the last change (where undo goes back to), if that is something else */
export function oldWire(r) {
  const was = undo.at(-1)?.routes.find((a) => key(a) === key(r));
  return was?.on && (!r.on || was.me !== r.me || was.feed !== r.feed) ? was : null;
}

/** back to the routing before the last change */
export function undoLast() {
  const u = undo.pop();
  if (!u) return;
  draft = u.routes.map((r) => ({ ...r }));
  showFps.draft = u.fps;
  sel = null;
  undoing = u.what;
  render();
}

/** what was changed on the page goes to the show (one at a time; what changed meanwhile goes after it) */
export function send() {
  const from = applied, want = copy(draft), fromFps = showFps.applied, fps = showFps.draft, what = changes().map((c) => c.text).join(" · "), back = undoing;
  undoing = null;
  sending = true;
  post("/api/outputs", { routes: want, ...(fps !== fromFps ? { fps } : {}) })
    .then((r) => r.json())
    .then((r) => {
      if (!r.ok && !r.partly) throw r.error;
      applied = want;
      showFps.applied = fps;
      if (back === null) { undo.push({ routes: from, fps: fromFps, what }); undo.splice(0, undo.length - 50); }
      status = (back !== null ? "undone: " + back : what) + (r.ok ? "" : " · in part: " + r.error);
    })
    .catch((e) => { draft = copy(from); showFps.draft = fromFps; sel = null; status = "not changed: " + (typeof e === "string" ? e : "switcher not reachable"); })
    .then(() => { sending = false; sends++; render(); });
}
