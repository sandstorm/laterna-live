// The arrangement: the show's grid layout (one for every ME; laterna_core::show::state::Arrangement, state.json).
// Every scene is a column with a button on every row (PVW, PGM, DSK 1..n). Arrange makes buttons visible or hidden:
// for this ME, else "*", else by role (keys on the DSK rows, the others on PVW / PGM). Hidden buttons leave a gap,
// so a scene stays in its column; a column with no visible button is left out.
import { sortedJson } from "../common.ts";
import type { Arrangement, Me, Scene, UiState } from "../generated/index.ts";
import { state, currentState, redraw, send } from "./link.ts";
import { lookById, lookOf } from "./looks.ts";
import { rebuild } from "./view.ts";

/** an arrangement edit the show has not confirmed yet: shown meanwhile */
let pendingArrangement: Arrangement | null = null;
let pendingSince = 0;

/** The arrangement shown: ours on its way, else the show's; every field there. */
export function arrangement(): Arrangement {
  const shown: Partial<Arrangement> = pendingArrangement ?? currentState().arrangement ?? {};
  return { order: shown.order ?? [], buttons: shown.buttons ?? {}, banks: shown.banks ?? {} };
}

/** A scene's name for its id: its own name in its look, else the catalog's (sources on air are named by id). */
export function nameOf(id: string): string {
  if (!state) return id;
  return lookById(id).name || (state.scenes.find((scene) => scene.id === id)?.name ?? id);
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
  const own = shown.buttons[me.name]?.[settingRow]?.[scene.id];
  const forAll = shown.buttons["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isDskRow(settingRow) === (lookOf(scene).role === "key");
}

/** Whether `scene` starts again when taken: as set in its look, else as its folder says. */
export function restartOf(scene: Scene): boolean {
  return lookOf(scene).autoRestart ?? scene.autoRestart;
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

/** An arrangement as text, whatever the order of its keys (to compare two). */
export function arrangementText(fields: Arrangement | null | undefined): string {
  return sortedJson([fields?.order ?? [], fields?.buttons ?? {}, fields?.banks ?? {}]);
}

/** The arrangement from now on: shown at once, sent to the show. */
export function saveArrangement(next: Arrangement): void {
  const order = next.order.length ? next.order : columns().map((i) => currentState().scenes[i].id);
  const saved: Arrangement = { order, buttons: next.buttons, banks: next.banks };
  pendingArrangement = saved;
  pendingSince = Date.now();
  rebuild();
  redraw();
  send({ do: "setArrangement", arrangement: saved });
}

/** A change of ours is shown until the show has it (or did not take it): then its arrangement, with the other pages'
 *  changes. */
export function settleArrangement(state: UiState): void {
  if (!pendingArrangement) return;
  const confirmed = arrangementText(state.arrangement) === arrangementText(pendingArrangement);
  if (confirmed || Date.now() - pendingSince > 3000) pendingArrangement = null;
}
