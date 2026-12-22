import type { SpeedEditorInput, SpeedEditorKey } from "../../../generated/index.ts";

/** The wheel's unit: it reports in multiples of this. */
export const RAW_PER_STEP = 360;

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
  return { pressed, steps: (now.jog - before.jog) / RAW_PER_STEP };
}
