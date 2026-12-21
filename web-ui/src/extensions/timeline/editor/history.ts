import type { Timeline, TimelineEdit } from "../../../generated/index.ts";
import { applied, edits } from "../model/tracks/edits.ts";

/** What one drag or key press did, both ways. It names only the records it changed: what others did meanwhile stays. */
interface Step {
  readonly undo: readonly TimelineEdit[];
  readonly redo: readonly TimelineEdit[];
}

/** What was done on this page, to be taken back and done again. */
export class History {
  #done: Step[] = [];
  #undone: Step[] = [];

  get canUndo(): boolean {
    return this.#done.length > 0;
  }

  get canRedo(): boolean {
    return this.#undone.length > 0;
  }

  /** `before` became `after`, as one step. */
  add(before: Timeline, after: Timeline): void {
    const redo = edits(before, after);
    if (!redo.length) return;
    this.#done = [...this.#done, { undo: edits(after, before), redo }];
    this.#undone = [];
  }

  /** The edits that take the last step back (null: there is none). */
  undo(): readonly TimelineEdit[] | null {
    const step = this.#done.at(-1);
    if (!step) return null;
    this.#done = this.#done.slice(0, -1);
    this.#undone = [...this.#undone, step];
    return step.undo;
  }

  /** The edits that do the step taken back last again. */
  redo(): readonly TimelineEdit[] | null {
    const step = this.#undone.at(-1);
    if (!step) return null;
    this.#undone = this.#undone.slice(0, -1);
    this.#done = [...this.#done, step];
    return step.redo;
  }

  /** The show refused something and has `timeline`: the last step goes if it is not in there, one taken back that still is comes
   *  back. */
  settle(timeline: Timeline): void {
    const isIn = (step: Step | undefined) => !!step && !edits(timeline, applied(timeline, step.redo)).length;
    if (isIn(this.#undone.at(-1))) this.redo();
    else if (!isIn(this.#done.at(-1))) this.#done = this.#done.slice(0, -1);
  }
}
