import type { Arrangement, Me, MeBanks, Scene, UiState } from "../../../generated/index.ts";
import { isDskRow, isVisible, rowsOf } from "../../../core/arrangement/arrangement.ts";
import { BANKS, columnCount, sceneIdsInBanks } from "../../../core/banks/banks.ts";
import type { Slots } from "./slots.ts";

/** The numbers of columns a bank can have. */
export const COLUMN_COUNTS: readonly number[] = [8, 10, 12, 16];

/** The ME's banks are `slots` from now on: the columns shown. (What is in columns beyond them stays there.) */
export function withSlots(state: UiState, me: Me, slots: Slots, cols = columnCount(state, me)): Arrangement {
  const own = state.show.arrangement.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  return withBanks(state, me, { ...own, cols, slots: all });
}

/** Another number of columns: every scene stays where it is, those past the last column are only not shown. */
export function withColumns(state: UiState, me: Me, cols: number): Arrangement {
  return withSlots(state, me, sceneIdsInBanks(state, me), cols);
}

/** How many scenes are in columns that are not shown. */
export function scenesBeyond(state: UiState, me: Me): number {
  const ids = new Set(state.show.scenes.map((scene) => scene.id));
  const hidden = (state.show.arrangement.banks[me.name]?.slots ?? []).flatMap((bank) => bank.slice(columnCount(state, me)));
  return hidden.filter((id) => id !== null && ids.has(id)).length;
}

/** Bank `n` is called `name` (empty: by its groups). */
export function withBankName(state: UiState, me: Me, n: number, name: string): Arrangement {
  const own = state.show.arrangement.banks[me.name];
  const names = Array.from({ length: BANKS }, (_, k) => (k === n ? name : (own?.names?.[k] ?? "")));
  return withBanks(state, me, { ...own, cols: columnCount(state, me), names });
}

/** Every scene in the ME's banks, group by group, in as many columns as they need; one that was hidden on all of the ME's
 *  rows gets a button again. */
export function withReset(state: UiState, me: Me): Arrangement {
  const { arrangement, scenes } = state.show;
  // (of the ME's own buttons only those it shows)
  const shown = Object.entries(arrangement.buttons[me.name] ?? {}).map(([row, ids]) => [row, Object.fromEntries(Object.entries(ids).filter(([, visible]) => visible))]);
  const own: Record<string, Record<string, boolean>> = Object.fromEntries(shown);
  const kept = { ...arrangement, buttons: { ...arrangement.buttons, [me.name]: own } };
  const hidden = scenes.filter((scene) => !rowsOf(me).some((row) => isVisible(kept, me, row, scene)));
  const again = Object.fromEntries(hidden.map((scene) => [scene.id, true]));
  const buttons = hidden.length ? { ...own, pvw: { ...own.pvw, ...again }, pgm: { ...own.pgm, ...again } } : own;
  const cols = COLUMN_COUNTS.find((count) => count >= columnCount(state, me) && count * BANKS >= scenes.length) ?? COLUMN_COUNTS.at(-1)!;
  const { slots: _dropped, ...rest } = arrangement.banks[me.name] ?? {};
  return { ...withBanks(state, me, { ...rest, cols }), buttons: { ...arrangement.buttons, [me.name]: buttons } };
}

/** Where a scene has buttons, if not just on PGM / PVW: "PGM K1", "K2", "off" (else empty). */
export function rowsBadge(state: UiState, me: Me, scene: Scene): string {
  const on = ["pvw", ...rowsOf(me).filter(isDskRow)].filter((row) => isVisible(state.show.arrangement, me, row, scene));
  if (!on.length) return "off";
  if (on.length === 1 && on[0] === "pvw") return "";
  return on.map((row) => (row === "pvw" ? "PGM" : `K${row.slice(3)}`)).join(" ");
}

function withBanks({ show: { arrangement } }: UiState, me: Me, banks: MeBanks): Arrangement {
  return { ...arrangement, banks: { ...arrangement.banks, [me.name]: banks } };
}
