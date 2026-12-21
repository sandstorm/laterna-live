import type { Automix, Gap, Take } from "../../../generated/index.ts";

/** The gaps between two takes that can be chosen (null: automix off). */
export const GAPS: readonly (Gap | null)[] = [null, { every: 4 }, { every: 8 }, { every: 16 }, { every: 32 }, { random: { min: 4, max: 16 } }];

/** Whether two gaps are the same (null: off). */
export function sameGap(a: Gap | null, b: Gap | null): boolean {
  return beatsOf(a) === beatsOf(b);
}

/** A gap in beats: "16", "4–16"; "off" for none. */
export function beatsOf(gap: Gap | null): string {
  if (!gap) return "off";
  return "every" in gap ? `${gap.every}` : `${gap.random.min}–${gap.random.max}`;
}

/** How each ME ran itself last: switched on again, it takes that way. */
export class LastTakes {
  readonly #takes = new Map<string, Take>();

  remember(me: string, automix: Automix | null): void {
    if (automix) this.#takes.set(me, automix.take);
  }

  /** The automix of `me` with another gap (null: off). */
  withGap(me: string, gap: Gap | null): Automix | null {
    return gap && { gap, take: this.#takes.get(me) ?? "auto" };
  }
}
