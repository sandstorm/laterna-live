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
  const shown: Partial<Layout> = pendingLayout ?? currentState().layout ?? {};
  return {
    order: shown.order ?? [],
    autoRestart: shown.autoRestart ?? {},
    cap: shown.cap ?? {},
    scale: shown.scale ?? {},
    vis: shown.vis ?? {},
    banks: shown.banks ?? {},
    names: shown.names ?? {},
  };
}

/** A scene's name for its id: its own name in the layout, else the catalog's (sources on air are named by id). */
export function nameOf(id: string): string {
  if (!state) return id;
  return layout().names[id] || (state.entries.find((scene) => scene.id === id)?.name ?? id);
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

/** Whether `scene` has a button on `row` of ME `me` in layout `shown`: as set for this ME, else for all, else by its role. PVW and
 *  PGM are one setting (written alike). */
export function visible(shown: Layout, me: Me, row: Row, scene: Scene): boolean {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = shown.vis[me.name]?.[settingRow]?.[scene.id];
  const forAll = shown.vis["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isKeyRow(settingRow) === (scene.role === "key");
}

/** Whether `scene` starts again when taken: as set in the layout, else as its folder says. */
export function restartOf(shown: Layout, scene: Scene): boolean {
  return scene.id in shown.autoRestart ? shown.autoRestart[scene.id] : scene.autoRestart;
}

/** Entry indexes of a group (all scenes without one) in column order: the layout's order first, the rest as the
 *  catalog lists them. */
export function columns(group?: number): number[] {
  const entries = currentState().entries;
  const indexOf = new Map(entries.map((scene, i) => [scene.id, i]));
  const ordered = layout()
    .order.filter((id) => indexOf.has(id))
    .map((id) => indexOf.get(id)!);
  entries.forEach((_, i) => {
    if (!ordered.includes(i)) ordered.push(i);
  });
  return ordered.filter((i) => group === undefined || entries[i].group === group);
}

/** The page's fields of a layout as text, whatever the order of their keys (to compare two). */
export function layoutText(fields: Layout | null | undefined): string {
  const sorted = (v: unknown): unknown => {
    if (!v || typeof v !== "object" || Array.isArray(v)) return v;
    const keys = Object.keys(v).sort();
    return Object.fromEntries(keys.map((k) => [k, sorted((v as Record<string, unknown>)[k])]));
  };
  const names = ["order", "autoRestart", "cap", "scale", "vis", "banks", "names"] as const;
  return JSON.stringify(names.map((name) => sorted(fields?.[name] ?? {})));
}

/** The layout from now on: shown at once, sent to the show. */
export function saveLayout(next: Layout): void {
  const order = next.order.length ? next.order : columns().map((i) => currentState().entries[i].id);
  const saved: Layout = { order, autoRestart: next.autoRestart, cap: next.cap, scale: next.scale, vis: next.vis, banks: next.banks, names: next.names };
  pendingLayout = saved;
  pendingSince = Date.now();
  rebuild();
  redraw();
  sendLayout(saved);
}

/** A change of ours is shown until the show has it (or did not take it): then its layout, with the other pages'
 *  changes. */
export function settleLayout(state: UiState): void {
  if (!pendingLayout) return;
  const confirmed = layoutText(state.layout) === layoutText(pendingLayout);
  if (confirmed || Date.now() - pendingSince > 3000) pendingLayout = null;
}
