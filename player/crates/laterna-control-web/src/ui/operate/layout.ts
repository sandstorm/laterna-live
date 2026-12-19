// The layout: the show's (one for every ME; laterna_core::show_state, state.json).
// Every scene is a column with a button on every row (PVW, PGM, KEY 1..n). Arrange makes buttons visible or hidden:
// for this ME, else "*", else by role (keys on the key rows, the others on PVW / PGM). Hidden buttons leave a gap,
// so a scene stays in its column; a column with no visible button is left out.
import type { Layout, Me, Scene, UiState } from "../generated/index.ts";
import { state, currentState, redraw, sendLayout } from "./link.ts";
import { rebuild } from "./view.ts";

/** a layout edit the show has not confirmed yet: shown meanwhile */
let pendingLayout: Layout | null = null;
let pendingSince = 0;

/** The layout shown: ours on its way, else the show's; every field there. */
export function layout(): Layout {
  const l: Partial<Layout> = pendingLayout ?? currentState().layout ?? {};
  return {
    order: l.order ?? [],
    restart: l.restart ?? {},
    cap: l.cap ?? {},
    scale: l.scale ?? {},
    vis: l.vis ?? {},
    banks: l.banks ?? {},
    names: l.names ?? {},
  };
}

/** A scene's name for its id: its own name in the layout, else the catalog's (sources on air are named by id). */
export function nameOf(id: string): string {
  if (!state) return id;
  return layout().names[id] || (state.entries.find((e) => e.id === id)?.name ?? id);
}

/** a row of the grid: "pvw", "pgm", "key1".."keyN" (layout names; the actions take the key index) */
export type Row = string;
export const isKeyRow = (row: Row): boolean => row.startsWith("key");
/** the key layer of a key row (0-based) */
export const keyIndex = (row: Row): number => Number(row.slice(3)) - 1;
/** The ME's rows: key1..keyN, pgm, pvw. */
export function rowsOf(me: Me): Row[] {
  return [...(me.keys ?? []).map((_, k) => "key" + (k + 1)), "pgm", "pvw"];
}
export function rowLabel(row: Row): string {
  return isKeyRow(row) ? "KEY " + row.slice(3) : row.toUpperCase();
}

/** Whether scene `e` has a button on `row` of ME `me`: as set for this ME, else for all, else by its role. PVW and
 *  PGM are one setting (written alike). */
export function visible(l: Layout, me: Me, row: Row, e: Scene): boolean {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = l.vis[me.name]?.[settingRow]?.[e.id];
  const forAll = l.vis["*"]?.[settingRow]?.[e.id];
  return own ?? forAll ?? isKeyRow(settingRow) === (e.role === "key");
}

/** Whether scene `e` starts again when taken: as set in the layout, else as its folder says. */
export function restartOf(l: Layout, e: Scene): boolean {
  return e.id in l.restart ? l.restart[e.id] : e.restart;
}

/** Entry indexes of a group (all scenes without one) in column order: the layout's order first, the rest as the
 *  catalog lists them. */
export function columns(group?: number): number[] {
  const entries = currentState().entries;
  const indexOf = new Map(entries.map((e, i) => [e.id, i]));
  const ordered = layout()
    .order.filter((id) => indexOf.has(id))
    .map((id) => indexOf.get(id)!);
  entries.forEach((_, i) => {
    if (!ordered.includes(i)) ordered.push(i);
  });
  return ordered.filter((i) => group === undefined || entries[i].group === group);
}

/** The page's fields of a layout as text, whatever the order of their keys (to compare two). */
export function layoutText(l: Layout | null | undefined): string {
  const sorted = (v: unknown): unknown => {
    if (!v || typeof v !== "object" || Array.isArray(v)) return v;
    const keys = Object.keys(v).sort();
    return Object.fromEntries(keys.map((k) => [k, sorted((v as Record<string, unknown>)[k])]));
  };
  const fields = ["order", "restart", "cap", "scale", "vis", "banks", "names"] as const;
  return JSON.stringify(fields.map((k) => sorted(l?.[k] ?? {})));
}

/** The layout from now on: shown at once, sent to the show. */
export function saveLayout(l: Layout): void {
  const order = l.order.length ? l.order : columns().map((i) => currentState().entries[i].id);
  const saved: Layout = { order, restart: l.restart, cap: l.cap, scale: l.scale, vis: l.vis, banks: l.banks, names: l.names };
  pendingLayout = saved;
  pendingSince = Date.now();
  rebuild();
  redraw();
  sendLayout(saved);
}

/** A change of ours is shown until the show has it (or did not take it): then its layout, with the other pages'
 *  changes. */
export function settleLayout(s: UiState): void {
  if (!pendingLayout) return;
  const confirmed = layoutText(s.layout) === layoutText(pendingLayout);
  if (confirmed || Date.now() - pendingSince > 3000) pendingLayout = null;
}
