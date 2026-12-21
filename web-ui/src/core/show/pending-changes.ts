import type { UiState } from "../../generated/index.ts";
import { sameJson } from "../json/json.ts";
import type { Shared } from "./show.ts";

/** How long a change is shown without the show having it: a slow show does not throw the page back. */
const HOLDS_MS = 3000;
/**
 * How long a change that replaced another one holds at least: the show may still pass through the first (A, B and back
 * to A within a moment: its A is the old one, its B comes after it).
 */
const PASSES_MS = 500;

/**
 * What was changed on this page and is on its way to the show. The show's value counts again as soon as it is the same,
 * or after a while (the show did not take it).
 */
export class PendingChanges {
  readonly #changes = new Map<string, Change>();

  /** `onExpired`: called once the show had its time to answer (one with nothing new to say sends no state). */
  add<T>(shared: Shared<T>, value: T, onExpired: () => void): void {
    this.#changes.set(shared.key, { shared: shared as Shared<unknown>, value, at: Date.now(), again: this.#changes.has(shared.key) });
    setTimeout(onExpired, HOLDS_MS + 20);
  }

  /** Forgets the changes that `received` has, and those the show did not take. */
  settle(received: UiState): void {
    for (const [key, change] of this.#changes) {
      const age = Date.now() - change.at;
      const arrived = sameJson(change.shared.of(received), change.value) && (!change.again || age >= PASSES_MS);
      if (arrived || age >= HOLDS_MS) this.#changes.delete(key);
    }
  }

  /** `received` with the changes in it. */
  over(received: UiState): UiState {
    return [...this.#changes.values()].reduce((state, { shared, value }) => shared.with(state, value), received);
  }
}

interface Change {
  shared: Shared<unknown>;
  value: unknown;
  /** when it was made (ms) */
  at: number;
  /** it replaced one that was still on its way */
  again: boolean;
}
