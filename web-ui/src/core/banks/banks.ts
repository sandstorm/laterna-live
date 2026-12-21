import type { Me, Scene, UiState } from "../../generated/index.ts";
import { columnsInOrder, isDskRow, isVisible, rowsOf, saveArrangement, type Row } from "../arrangement/arrangement.ts";
import type { Shared, Show } from "../show/show.ts";

/** How many banks an ME has: sets of columns, one of them shown. */
export const BANKS = 8;

/** A bank: per column, the scene's index or null. */
export type Bank = (number | null)[];

/** How many columns a bank of the ME has. */
export function columnCount(state: UiState, me: Me): number {
  return state.show.arrangement.banks[me.name]?.cols ?? 8;
}

/** The ME's banks: its own, else its visible scenes group by group, one bank after the other. */
export function banksOf(state: UiState, me: Me): Bank[] {
  const cols = columnCount(state, me);
  const filled = ownBanks(state, me) ?? banksByGroup(state, me, cols);
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_, c) => filled[k]?.[c] ?? null));
}

/** The ME's banks with the scenes' ids. */
export function sceneIdsInBanks(state: UiState, me: Me): (string | null)[][] {
  return banksOf(state, me).map((bank) => bank.map((i) => (i === null ? null : state.show.scenes[i].id)));
}

/** The visible PVW buttons of a bank, in order: what the keys 1 to 9 cue. */
export function numberedScenes(state: UiState, me: Me, bank: Bank): number[] {
  const { arrangement, scenes } = state.show;
  return bank.filter((i): i is number => i !== null && isVisible(arrangement, me, "pvw", scenes[i]));
}

/** The active ME shows bank `n`. */
export function showBank(show: Show, n: number): void {
  if (n < 0 || n >= BANKS) return;
  show.change(bankOfMe(show.activeMe.name), n, { do: "bank", me: show.state.show.activeMe, bank: n });
}

/** The groups a bank's scenes are from. */
export function groupsIn(state: UiState, bank: Bank): string {
  const { scenes, groups } = state.show;
  const names = bank.flatMap((i) => (i === null ? [] : (groups[scenes[i].group]?.name ?? [])));
  return [...new Set(names)].join(", ");
}

/** A bank's name: its own, else the groups its scenes are from. */
export function bankName(state: UiState, me: Me, n: number, bank: Bank): string {
  return state.show.arrangement.banks[me.name]?.names?.[n] || groupsIn(state, bank);
}

/** `scene` gets a button on `row` of the ME, or loses it. Every scene stays in its place, also one without a button. */
export function setVisible(show: Show, me: Me, { row, scene, visible }: { row: Row; scene: Scene; visible: boolean }): void {
  const { arrangement } = show.state.show;
  const own = arrangement.banks[me.name];
  const kept = { ...own, cols: columnCount(show.state, me), slots: sceneIdsInBanks(show.state, me) };
  const banks = own?.slots ? arrangement.banks : { ...arrangement.banks, [me.name]: kept };
  const buttons = { ...arrangement.buttons[me.name] };
  for (const each of isDskRow(row) ? [row] : ["pvw", "pgm"]) buttons[each] = { ...buttons[each], [scene.id]: visible };
  saveArrangement(show, { ...arrangement, banks, buttons: { ...arrangement.buttons, [me.name]: buttons } });
}

function ownBanks(state: UiState, me: Me): Bank[] | undefined {
  const indexOf = new Map(state.show.scenes.map((scene, i) => [scene.id, i]));
  const slots = state.show.arrangement.banks[me.name]?.slots;
  return slots?.map((bank) => bank.map((id) => (id === null ? null : (indexOf.get(id) ?? null))));
}

function banksByGroup(state: UiState, me: Me, cols: number): Bank[] {
  const { arrangement, scenes, groups } = state.show;
  const hasButton = (i: number) => rowsOf(me).some((row) => isVisible(arrangement, me, row, scenes[i]));
  const placed = groups.flatMap((_, group) => columnsInOrder(state, group)).filter(hasButton);
  return Array.from({ length: BANKS }, (_, k) => placed.slice(k * cols, (k + 1) * cols));
}

/** The bank the ME called `name` shows. */
const bankOfMe = (name: string): Shared<number> => ({
  key: `bank ${name}`,
  of: (state) => state.live.mes.find((me) => me.name === name)?.bank ?? 0,
  with: (state, bank) => {
    const mes = state.live.mes.map((me) => (me.name === name ? { ...me, bank } : me));
    return { ...state, live: { ...state.live, mes } };
  },
});
