import type { SpeedEditorInput } from "../../generated/index.ts";

/** The Speed Editor wheel's units for a quarter turn while it says where it stands (laterna-core's `QUARTER_TURN`). */
export const QUARTER_TURN_UNITS = 4096;

/** Where the wheel is, in degrees clockwise: in SHTL where it stands, else how far it turned since the show started. */
export function wheelDegrees({ jog, shuttle }: SpeedEditorInput): number {
  return jog + (shuttle / QUARTER_TURN_UNITS) * 90;
}
