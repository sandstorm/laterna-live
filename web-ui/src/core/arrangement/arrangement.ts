import type { Arrangement, Me, Scene, UiState } from "../../generated/index.ts";
import type { Shared, Show } from "../show/show.ts";

/**
 * A row of the grid: "pvw", "pgm", "dsk1".."dskN".
 *
 * Every scene is a column with a button on every row. The arrangement makes buttons visible or hidden: for one ME, else
 * for all ("*"), else by the scene's role (keys on the DSK rows, the others on PVW / PGM).
 */
export type Row = string;

/** The ME's rows from the top: dsk1..dskN, pgm, pvw. */
export function rowsOf(me: Me): Row[] {
  return [...me.dsks.map((_, k) => `dsk${k + 1}`), "pgm", "pvw"];
}

export function isDskRow(row: Row): boolean {
  return row.startsWith("dsk");
}

/** The DSK of a DSK row (0..). */
export function dskIndex(row: Row): number {
  return Number(row.slice(3)) - 1;
}

export function rowLabel(row: Row): string {
  return isDskRow(row) ? `DSK ${row.slice(3)}` : row.toUpperCase();
}

/** Whether `scene` has a button on `row` of ME `me`. PVW and PGM are one setting. */
export function isVisible(arrangement: Arrangement, me: Me, row: Row, scene: Scene): boolean {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = arrangement.buttons[me.name]?.[settingRow]?.[scene.id];
  const forAll = arrangement.buttons["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isDskRow(settingRow) === (scene.look.role === "key");
}

/** The indexes of a group's scenes (of all without one) in column order: the arrangement's first, the rest as the catalog
 *  lists them. */
export function columnsInOrder(state: UiState, group?: number): number[] {
  const { scenes, arrangement } = state.show;
  const indexOf = new Map(scenes.map((scene, i) => [scene.id, i]));
  const ordered = new Set(arrangement.order.flatMap((id) => indexOf.get(id) ?? []));
  scenes.forEach((_, i) => ordered.add(i));
  return [...ordered].filter((i) => group === undefined || scenes[i].group === group);
}

/** The arrangement from now on: seen at once, sent to the show. */
export function saveArrangement(show: Show, next: Arrangement): void {
  const { scenes } = show.state.show;
  const order = next.order.length ? next.order : columnsInOrder(show.state).map((i) => scenes[i].id);
  const arrangement: Arrangement = { ...next, order };
  show.change(ARRANGEMENT, arrangement, { do: "setArrangement", arrangement });
}

const ARRANGEMENT: Shared<Arrangement> = {
  key: "arrangement",
  of: (state) => state.show.arrangement,
  with: (state, arrangement) => ({ ...state, show: { ...state.show, arrangement } }),
};
