import type { Param } from "../../generated/index.ts";

/** A control of one kind. */
export type ParamOf<K extends Param["kind"]> = Extract<Param, { kind: K }>;
/** A number with a range. */
export type RangedParam = ParamOf<"float"> & { min: number; max: number };

/** Every scene's first control: how strongly the beat and the sound move it. */
export const INTENSITY = "@audio";

export function isRanged(param: Param): param is RangedParam {
  return param.kind === "float" && param.min !== null && param.max !== null && param.max > param.min;
}

/** It has a vertical fader, on the page and on the APC. */
export function hasFader(param: Param): boolean {
  return isRanged(param) || param.kind === "color";
}
