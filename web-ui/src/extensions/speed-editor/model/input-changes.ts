import type { SpeedEditorInput, SpeedEditorKey } from "../../../generated/index.ts";

/** The degrees of the wheel that make a step while it counts steps (the show adds up how far it turned, in degrees): 45 steps a turn. */
export const DEGREES_PER_STEP = 8;
/** The wheel's units for a quarter turn while it says where it stands (laterna-core's `QUARTER_TURN`). */
export const QUARTER_TURN_UNITS = 4096;

/** What happened between two reports of the device: the keys that went down (in the order of the key's name; a key pressed
 *  twice is there twice) and the wheel's steps. */
export interface InputChanges {
  readonly pressed: readonly SpeedEditorKey[];
  readonly steps: number;
}

/** What happened from `before` to `now`. Counts that went back (the show started again) count as nothing. */
export function changes(before: SpeedEditorInput, now: SpeedEditorInput): InputChanges {
  const keys = Object.keys(now.presses).sort() as SpeedEditorKey[];
  const pressed = keys.flatMap((key) => Array<SpeedEditorKey>(Math.max(0, (now.presses[key] ?? 0) - (before.presses[key] ?? 0))).fill(key));
  return { pressed, steps: (now.jog - before.jog) / DEGREES_PER_STEP };
}
