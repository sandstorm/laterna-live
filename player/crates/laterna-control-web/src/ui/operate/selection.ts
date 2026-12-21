// SEL: the scene whose controls the strip shows. It is the show's (shared with the APC and other pages).
import type { UiState } from "../generated/index.ts";
import { change, shown, type Shared } from "./changes.ts";
import { keep, kept, ui } from "./ui.ts";

const KEPT = "cn-sel";
const SELECTED: Shared<string | null> = { key: "selected", of: (state) => state.selected ?? null };

/** The selected scene (null: none). */
export function selected(): string | null {
  return shown(SELECTED);
}

/** Selects scene `id` (null: none), here and for the show. */
export function select(id: string | null): void {
  change(SELECTED, id, { do: "select", scene: id });
}

/** With the first state: the scene selected here last time, where the show has none. Then this device keeps the
 *  selected one. */
export function keepSelection(state: UiState): void {
  if (!ui.selectionOffered) {
    ui.selectionOffered = true;
    const last = kept(KEPT);
    if (last && !state.selected) select(last);
  }
  if (kept(KEPT) !== selected()) keep(KEPT, selected());
}
