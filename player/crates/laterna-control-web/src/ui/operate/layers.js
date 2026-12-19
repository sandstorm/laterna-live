// Layers: eight sets of columns per ME, as the show has them (laterna_core::layers), one of them shown.
import { el } from "../common.js";
import { state, message, redraw } from "./link.js";
import { layout, saveLayout, keyRow, rowsOf, rowLabel, visible, columns } from "./layout.js";

export const LAYERS = 8;
export const colsOf = (b) => layout().layers[b.name]?.cols ?? 8;
/** per layer, per column: the patch's entry index or null */
export function layersOf(b) {
  const l = layout(), es = state.entries, cols = colsOf(b), own = l.layers[b.name]?.slots;
  let ls;
  if (own) {
    const idx = new Map(es.map((e, i) => [e.id, i]));
    ls = own.map((x) => x.map((id) => idx.get(id) ?? null));
  } else {
    const rows = rowsOf(b), all = (state.groups ?? []).flatMap((_, g) => columns(g)).filter((i) => rows.some((r) => visible(l, b, r, es[i])));
    ls = Array.from({ length: LAYERS }, (_, k) => all.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: LAYERS }, (_, k) => Array.from({ length: cols }, (_, c) => ls[k]?.[c] ?? null));
}
export const slotIds = (b) => layersOf(b).map((l) => l.map((i) => (i == null ? null : state.entries[i].id)));

let layerSet = null; // ours until the show has it: {me, n, at}
export function layerOf(b) {
  if (layerSet && (layerSet.me !== b.name || b.layer === layerSet.n || Date.now() - layerSet.at > 600)) layerSet = null;
  return layerSet?.n ?? b.layer ?? 0;
}
export function showLayer(n) {
  const b = state.mes[state.active];
  if (n < 0 || n >= LAYERS) return;
  layerSet = { me: b.name, n, at: Date.now() };
  message({ layer: { me: b.name, n } });
  redraw();
}
/** a layer's name: its own (arrange), else the groups its patches are from */
export const layerName = (b, n, l) => layout().layers[b.name]?.names?.[n] || groupsOf(l);
export const groupsOf = (l) => [...new Set(l.filter((i) => i != null).map((i) => state.groups?.[state.entries[i].group]?.name))].join(", ");

/** which rows of the ME the patch has a button on, to switch */
export function rowButtons(b, e) {
  return ["pvw", ...rowsOf(b).filter(keyRow)].map((row) => {
    const on = visible(layout(), b, row, e), x = el("button", "rowb" + (on ? " on" : ""), row === "pvw" ? "PGM / PVW" : rowLabel(row));
    x.onclick = () => setVisible(b, row, e, !on);
    return x;
  });
}

function setVisible(b, row, e, on) {
  const l = layout(), own = l.layers[b.name];
  // every patch stays in its place, also one that has no button any more
  const layers = own?.slots ? l.layers : { ...l.layers, [b.name]: { ...own, cols: colsOf(b), slots: slotIds(b) } };
  const me = { ...(l.vis[b.name] ?? {}) };
  for (const r of keyRow(row) ? [row] : ["pvw", "pgm"]) me[r] = { ...(me[r] ?? {}), [e.id]: on };
  saveLayout({ ...l, layers, vis: { ...l.vis, [b.name]: me } });
}
