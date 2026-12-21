// The arrangement: the show's grid layout (one for every ME; laterna_core::show::state::Arrangement, state.json).
// Every scene is a column with a button on every row (PVW, PGM, DSK 1..n). Arrange makes buttons visible or hidden:
// for this ME, else "*", else by role (keys on the DSK rows, the others on PVW / PGM). Hidden buttons leave a gap,
// so a scene stays in its column; a column with no visible button is left out.
import type { Arrangement, Me, Scene } from "../generated/index.ts";
import { state, currentState } from "./link.ts";
import { change, shown, type Shared } from "./changes.ts";
import { lookById, lookOf } from "./looks.ts";

/** the show's arrangement, every field there */
const ARRANGEMENT: Shared<Arrangement> = {
  key: "arrangement",
  of: (state) => {
    const theirs: Partial<Arrangement> = state.arrangement ?? {};
    return { order: theirs.order ?? [], buttons: theirs.buttons ?? {}, banks: theirs.banks ?? {} };
  },
};

/** The arrangement shown: ours on its way, else the show's. */
export function arrangement(): Arrangement {
  return shown(ARRANGEMENT);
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

/** The arrangement from now on: shown at once, sent to the show. */
export function saveArrangement(next: Arrangement): void {
  const order = next.order.length ? next.order : columns().map((i) => currentState().scenes[i].id);
  const saved: Arrangement = { order, buttons: next.buttons, banks: next.banks };
  change(ARRANGEMENT, saved, { do: "setArrangement", arrangement: saved });
}
