// What arrange changes in the ME's banks: a scene put into a place or out, the column count, a bank's name, RESET.
import { byId } from "../common.ts";
import type { Me } from "../generated/index.ts";
import { currentState, redraw } from "./link.ts";
import { arrangement, saveArrangement, rowsOf, visible } from "./arrangement.ts";
import { BANKS, columnsOf, slotIds } from "./banks.ts";
import { buildArrange } from "./arrange.ts";

/** a place in the banks: bank `bank`, column `column` */
export interface Place {
  bank: number;
  column: number;
}
export type Slots = (string | null)[][];

/** the column counts arrange offers */
export const COLUMN_COUNTS = [8, 10, 12, 16];

/** RESET was tapped once: a second tap resets (for a few seconds) */
export let resetAsked = false;

/** The ME's banks from now on; `slots`: the columns shown now (what is in columns beyond them stays there). */
export function saveSlots(me: Me, slots: Slots, cols = columnsOf(me)): void {
  const now = arrangement();
  const own = now.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  saveArrangement({ ...now, banks: { ...now.banks, [me.name]: { cols, slots: all, ...(own?.names && { names: own.names }) } } });
}

/** Another number of columns, for this ME: every scene stays where it is. The columns past the last are only not
 *  shown. */
export function setColumns(me: Me, cols: number): void {
  saveSlots(me, slotIds(me), cols);
}

/** How many scenes are in columns that are not shown. */
export function scenesBeyond(me: Me): number {
  const scenes = currentState().scenes;
  const own = arrangement().banks[me.name]?.slots ?? [];
  return own
    .flatMap((bank) => bank.slice(columnsOf(me)))
    .filter((id) => id !== null && scenes.some((scene) => scene.id === id)).length;
}

/** Bank `n` of the ME is called `name` from now on (empty: by its groups). */
export function nameBank(me: Me, n: number, name: string): void {
  const now = arrangement();
  const own = now.banks[me.name] ?? { cols: 8 };
  const names = Array.from({ length: BANKS }, (_, k) => (k === n ? name : (own.names?.[k] ?? "")));
  saveArrangement({ ...now, banks: { ...now.banks, [me.name]: { ...own, names } } });
}

/** The banks with scene `id` at `to` (null: nowhere), taken from `from` (null: from the scenes below). A taken place
 *  makes room: the scenes from there on move up by one, as far as the nearest gap (first the one it left, in the same
 *  bank); in a full bank the last one goes to the next free place. null: no place for it. */
export function placed(old: Slots, id: string, from: Place | null, to: Place | null): Slots | null {
  const slots = old.map((bank) => [...bank]);
  if (from) slots[from.bank][from.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    let gap = from?.bank === to.bank ? from.column : bank.indexOf(null, to.column);
    if (gap < 0) gap = bank.lastIndexOf(null, to.column);
    if (gap < 0) {
      // the bank is full: its last one goes to the next bank with room
      const next = [...slots.slice(to.bank + 1), ...slots.slice(0, to.bank)].find((b) => b.includes(null));
      if (!next) return null;
      gap = bank.length - 1;
      next[next.indexOf(null)] = bank[gap];
    }
    bank.splice(gap, 1);
    bank.splice(to.column, 0, null);
  }
  bank[to.column] = id;
  return slots;
}

/** Puts scene `id` from `from` to `to` (see `placed`); where there is no place, nothing changes. */
export function putScene(me: Me, id: string, from: Place | null, to: Place | null): void {
  const slots = placed(slotIds(me), id, from, to);
  if (slots) saveSlots(me, slots);
  else redraw();
}

/** Every scene into the ME's banks, group by group; one that was hidden on all of the ME's rows gets a button again. */
function resetBanks(me: Me): void {
  const now = arrangement();
  const scenes = currentState().scenes;
  // the ME's own buttons, only those it shows
  const own: Record<string, Record<string, boolean>> = {};
  for (const [row, ids] of Object.entries(now.buttons[me.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const buttons = { ...now.buttons, [me.name]: own };
  for (const scene of scenes) {
    if (rowsOf(me).some((row) => visible({ ...now, buttons }, me, row, scene))) continue;
    for (const row of ["pvw", "pgm"]) (own[row] ??= {})[scene.id] = true;
  }
  const { slots: _dropped, ...rest } = now.banks[me.name] ?? {};
  // as many columns as they all need
  rest.cols = COLUMN_COUNTS.find((n) => n >= columnsOf(me) && n * BANKS >= scenes.length) ?? 16;
  saveArrangement({ ...now, buttons, banks: { ...now.banks, [me.name]: rest } });
}

/** RESET asks once more first (an arrangement made by hand is gone after it). */
export function pressReset(me: Me): void {
  if (resetAsked) {
    resetBanks(me);
    return;
  }
  resetAsked = true;
  buildArrange(me);
  setTimeout(() => {
    resetAsked = false;
    if (!byId("arrange").hidden) buildArrange(me);
  }, 4000);
}
