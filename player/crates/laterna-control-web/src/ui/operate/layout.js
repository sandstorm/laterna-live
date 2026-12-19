// The layout: the show's (one for every ME).
// the show's state (state.json; laterna_core::show_state, version 3 of the old layout.json): {"order": [ids], "restart": {id: bool}, "cap": {id: {fps, blend}},
//                                    "vis": {"<ME>" | "*": {"pvw" | "pgm" | "keyN": {id: bool}}}}
// Every patch is a column with a button on every row (PVW, PGM, KEY 1..n). Setup makes buttons visible or hidden: for
// this ME, else "*", else by name (key-… / lt-… on the key rows, the others on PVW / PGM). Hidden buttons leave a
// gap, so a patch stays in its column; a column with no visible button is left out.
import { state, redraw, sendLayout } from "./link.js";
import { rebuild } from "./view.js";

// a layout edit not yet confirmed by the server: shown meanwhile
let pendingLayout = null;
let pendingAt = 0;

export function layout() {
  const l = pendingLayout ?? state.layout ?? {};
  return { order: l.order ?? [], restart: l.restart ?? {}, cap: l.cap ?? {}, scale: l.scale ?? {}, vis: l.vis ?? {}, layers: l.layers ?? {}, names: l.names ?? {} };
}

/** a patch's name for its id (sources on air are named by id: "video/03-lt-bar") */
export function nameOf(id) {
  return (state && layout().names[id]) || (state?.entries.find((e) => e.id === id)?.name ?? id);
}

export const keyRow = (row) => row.startsWith("key");
/** the ME's rows: pvw, pgm, key1..keyN (layout names; the actions take the key index) */
export const rowsOf = (b) => [...(b.keys ?? []).map((_, k) => "key" + (k + 1)), "pgm", "pvw"];
export const rowLabel = (row) => (keyRow(row) ? "KEY " + row.slice(3) : row.toUpperCase());

/** PVW and PGM are one setting (layout row "pvw", "pgm" written alike) */
const visRow = (row) => (row === "pgm" ? "pvw" : row);
export function visible(l, b, row, e) {
  row = visRow(row);
  const own = l.vis[b.name]?.[row]?.[e.id], all = l.vis["*"]?.[row]?.[e.id];
  return own ?? all ?? (keyRow(row) ? e.keyByName : !e.keyByName);
}
export const restartOf = (l, e) => (e.id in l.restart ? l.restart[e.id] : e.restart);

/** entry indexes of a group in column order (the layout's order first, the rest as the catalog lists them) */
export function columns(group) {
  const l = layout();
  const es = state.entries;
  const idx = new Map(es.map((e, i) => [e.id, i]));
  const cols = l.order.filter((id) => idx.has(id)).map((id) => idx.get(id));
  es.forEach((e, i) => { if (!cols.includes(i)) cols.push(i); });
  return cols.filter((i) => group === undefined || es[i].group === group);
}

/** the page's fields of two layouts, whatever the order of their keys */
export const layoutText = (l) => {
  const sorted = (v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])])) : v);
  return JSON.stringify(["order", "restart", "cap", "scale", "vis", "layers", "names"].map((k) => sorted(l?.[k] ?? {})));
};
const sameLayout = (a, b) => layoutText(a) === layoutText(b);

export function saveLayout(l) {
  const out = { order: l.order.length ? l.order : columns().map((i) => state.entries[i].id), restart: l.restart, cap: l.cap, scale: l.scale, vis: l.vis, layers: l.layers, names: l.names };
  pendingLayout = out;
  pendingAt = Date.now();
  rebuild();
  redraw();
  sendLayout(out);
}

/** a change of ours until the show has it (or did not take it): then its layout, with the other pages' changes */
export function settleLayout(s) {
  if (pendingLayout && (sameLayout(s.layout, pendingLayout) || Date.now() - pendingAt > 3000)) pendingLayout = null;
}
