// "Changed here, the show does not have it yet": a value of the show that the operator changes is shown at once and
// sent; the show's value counts again as soon as it is the same, or after a while (the show did not take it). The one
// place for that: the bank, SEL, the arrangement and the looks all go through here.
import { sortedJson } from "../common.ts";
import type { Command, UiState } from "../generated/index.ts";
import { currentState, redraw, send } from "./link.ts";
import { ui } from "./ui.ts";

/** how long (ms) a change is shown without the show having it: a slow show does not throw the page back */
const HOLDS_MS = 3000;
/** how long (ms) a change that replaced another one holds at least: the show may still pass through the first (A, B
 *  and back to A within a moment: its A is the old one, its B comes after it) */
const PASSES_MS = 500;

/** a value of the show that this page changes: a key of its own, and where it is in the state */
export interface Shared<T> {
  key: string;
  of: (state: UiState) => T;
}

/** The value to show: ours on its way, else the show's (`theirs`, where the caller has it at hand). */
export function shown<T>(shared: Shared<T>, theirs: T = shared.of(currentState())): T {
  const change = ui.changes.get(shared.key);
  return change ? (change.value as T) : theirs;
}

/** what `settle` compares a change with, by its key */
const inState = new Map<string, (state: UiState) => unknown>();

/** The value is `value` from now on: shown at once, sent to the show with `command`. */
export function change<T>(shared: Shared<T>, value: T, command: Command): void {
  inState.set(shared.key, shared.of);
  ui.changes.set(shared.key, { value, at: Date.now(), again: ui.changes.has(shared.key) });
  send(command);
  redraw();
  // (a show with nothing new to say sends no state: a change it did not take ends here)
  setTimeout(redraw, HOLDS_MS + 20);
}

/** Before a state is drawn: the changes it has, and those the show did not take, are no longer ours. */
export function settle(state: UiState): void {
  for (const [key, { value, at, again }] of ui.changes) {
    const age = Date.now() - at;
    const arrived = sortedJson(inState.get(key)!(state)) === sortedJson(value) && (!again || age >= PASSES_MS);
    if (arrived || age >= HOLDS_MS) ui.changes.delete(key);
  }
}
