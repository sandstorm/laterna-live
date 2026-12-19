// The arrangement: the show's (one for every ME; laterna_core::show_state, state.json).
// Every scene is a column with a button on every row (PVW, PGM, DSK 1..n). Arrange makes buttons visible or hidden:
// for this ME, else "*", else by role (keys on the DSK rows, the others on PVW / PGM). Hidden buttons leave a gap,
// so a scene stays in its column; a column with no visible button is left out.
import type { Arrangement, Me, Scene, UiState } from "../generated/index.ts";
import { state, currentState, redraw, sendArrangement } from "./link.ts";
import { rebuild } from "./view.ts";

/** an arrangement edit the show has not confirmed yet: shown meanwhile */
let pendingArrangement: Arrangement | null = null;
let pendingSince = 0;

/** The arrangement shown: ours on its way, else the show's; every field there. */
export function arrangement(): Arrangement {
  const shown: Partial<Arrangement> = pendingArrangement ?? currentState().showState ?? {};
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

/** A scene's name for its id: its own name in the arrangement, else the catalog's (sources on air are named by id). */
export function nameOf(id: string): string {
  if (!state) return id;
  return arrangement().names[id] || (state.scenes.find((scene) => scene.id === id)?.name ?? id);
}

/** a row of the grid: "pvw", "pgm", "dsk1".."dskN" (arrangement names; the actions take the DSK's index) */
export type Row = string;
export const isDskRow = (row: Row): boolean => row.startsWith("dsk");
/** the DSK of a DSK row (0-based) */
export const dskIndex = (row: Row): number => Number(row.slice(3)) - 1;
/** The ME's rows: dsk1..dskN, pgm, pvw. */
export function rowsOf(me: Me): Row[] {
  return [...(me.dsks ?? []).map((_, k) => "dsk" + (k + 1)), "pgm", "pvw"];
}
export function rowLabel(row: Row): string {
  return isDskRow(row) ? "DSK " + row.slice(3) : row.toUpperCase();
}

/** Whether `scene` has a button on `row` of ME `me` in arrangement `shown`: as set for this ME, else for all, else by its role. PVW and
 *  PGM are one setting (written alike). */
export function visible(shown: Arrangement, me: Me, row: Row, scene: Scene): boolean {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = shown.vis[me.name]?.[settingRow]?.[scene.id];
  const forAll = shown.vis["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isDskRow(settingRow) === (scene.role === "key");
}

/** Whether `scene` starts again when taken: as set in the arrangement, else as its folder says. */
export function restartOf(shown: Arrangement, scene: Scene): boolean {
  return scene.id in shown.autoRestart ? shown.autoRestart[scene.id] : scene.autoRestart;
}

/** Entry indexes of a group (all scenes without one) in column order: the arrangement's order first, the rest as the
 *  catalog lists them. */
export function columns(group?: number): number[] {
  const scenes = currentState().scenes;
  const indexOf = new Map(scenes.map((scene, i) => [scene.id, i]));
  const ordered = arrangement()
    .order.filter((id) => indexOf.has(id))
    .map((id) => indexOf.get(id)!);
  scenes.forEach((_, i) => {
    if (!ordered.includes(i)) ordered.push(i);
  });
  return ordered.filter((i) => group === undefined || scenes[i].group === group);
}

/** The page's fields of an arrangement as text, whatever the order of their keys (to compare two). */
export function arrangementText(fields: Arrangement | null | undefined): string {
  const sorted = (v: unknown): unknown => {
    if (!v || typeof v !== "object" || Array.isArray(v)) return v;
    const keys = Object.keys(v).sort();
    return Object.fromEntries(keys.map((k) => [k, sorted((v as Record<string, unknown>)[k])]));
  };
  const names = ["order", "autoRestart", "cap", "scale", "vis", "banks", "names"] as const;
  return JSON.stringify(names.map((name) => sorted(fields?.[name] ?? {})));
}

/** The arrangement from now on: shown at once, sent to the show. */
export function saveArrangement(next: Arrangement): void {
  const order = next.order.length ? next.order : columns().map((i) => currentState().scenes[i].id);
  const saved: Arrangement = { order, autoRestart: next.autoRestart, cap: next.cap, scale: next.scale, vis: next.vis, banks: next.banks, names: next.names };
  pendingArrangement = saved;
  pendingSince = Date.now();
  rebuild();
  redraw();
  sendArrangement(saved);
}

/** A change of ours is shown until the show has it (or did not take it): then its arrangement, with the other pages'
 *  changes. */
export function settleArrangement(state: UiState): void {
  if (!pendingArrangement) return;
  const confirmed = arrangementText(state.showState) === arrangementText(pendingArrangement);
  if (confirmed || Date.now() - pendingSince > 3000) pendingArrangement = null;
}
