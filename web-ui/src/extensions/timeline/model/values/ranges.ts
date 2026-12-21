import type { Keyframe, Param } from "../../../../generated/index.ts";
import { isRanged } from "../../../../core/params/params.ts";

/** What a number's lane shows from its lower to its upper edge. */
export interface Range {
  readonly min: number;
  readonly max: number;
  /** The value has these limits itself. */
  readonly isFixed: boolean;
}

/** The range of a number: its own, else that of its keyframes with some room. */
export function rangeOf(param: Param, keyframes: readonly Keyframe[]): Range {
  if (isRanged(param)) return { min: param.min, max: param.max, isFixed: true };
  const values = keyframes.map(({ value }) => Number(value));
  const [min, max] = [Math.min(...values), Math.max(...values)];
  const room = (max - min) / 4 || Math.abs(max) / 2 || 1;
  return { min: min - room, max: max + room, isFixed: false };
}
