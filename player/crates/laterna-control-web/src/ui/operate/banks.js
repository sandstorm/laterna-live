// Banks: eight sets of columns per ME, as the show has them (laterna_core::banks), one of them shown.
import { el } from "../common.js";
import { state, message, redraw } from "./link.js";
import { layout, saveLayout, keyRow, rowsOf, rowLabel, visible, columns } from "./layout.js";

export const BANKS = 8;
export const colsOf = (b) => layout().banks[b.name]?.cols ?? 8;
/** per bank, per column: the patch's entry index or null */
export function banksOf(b) {
  const l = layout(), es = state.entries, cols = colsOf(b), own = l.banks[b.name]?.slots;
  let ls;
  if (own) {
    const idx = new Map(es.map((e, i) => [e.id, i]));
    ls = own.map((x) => x.map((id) => idx.get(id) ?? null));
  } else {
    const rows = rowsOf(b), all = (state.groups ?? []).flatMap((_, g) => columns(g)).filter((i) => rows.some((r) => visible(l, b, r, es[i])));
    ls = Array.from({ length: BANKS }, (_, k) => all.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_, c) => ls[k]?.[c] ?? null));
}
export const slotIds = (b) => banksOf(b).map((l) => l.map((i) => (i == null ? null : state.entries[i].id)));

let bankSet = null; // ours until the show has it: {me, n, at}
export function bankOf(b) {
  if (bankSet && (bankSet.me !== b.name || b.bank === bankSet.n || Date.now() - bankSet.at > 600)) bankSet = null;
  return bankSet?.n ?? b.bank ?? 0;
}
export function showBank(n) {
  const b = state.mes[state.active];
  if (n < 0 || n >= BANKS) return;
  bankSet = { me: b.name, n, at: Date.now() };
  message({ bank: { me: b.name, n } });
  redraw();
}
/** a bank's name: its own (arrange), else the groups its patches are from */
export const bankName = (b, n, l) => layout().banks[b.name]?.names?.[n] || groupsOf(l);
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
  const l = layout(), own = l.banks[b.name];
  // every patch stays in its place, also one that has no button any more
  const banks = own?.slots ? l.banks : { ...l.banks, [b.name]: { ...own, cols: colsOf(b), slots: slotIds(b) } };
  const me = { ...(l.vis[b.name] ?? {}) };
  for (const r of keyRow(row) ? [row] : ["pvw", "pgm"]) me[r] = { ...(me[r] ?? {}), [e.id]: on };
  saveLayout({ ...l, banks, vis: { ...l.vis, [b.name]: me } });
}
