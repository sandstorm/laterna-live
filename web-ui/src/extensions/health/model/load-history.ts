import type { Me } from "../../../generated/index.ts";

/** A second of an ME's load: shares of a frame's time, 0.. */
export interface LoadSecond {
  /** the second it was (since 1970) */
  readonly second: number;
  /** what the fullest part used */
  readonly used: number;
  /** the GPU: the scenes on air, the one on preview, the mixer and the rest */
  readonly gpu: readonly [air: number, preview: number, rest: number];
}

const SECONDS = 60;
/** Values further apart than this are no line (seconds). */
const GAP = 4;

/** The load of each ME over the last minute, a value a second: this page's own record. */
export class LoadHistory {
  readonly #byMe = new Map<string, LoadSecond[]>();

  /** Records the load of `me` in `second`, once. */
  record(me: Me, second: number): void {
    const past = this.lastMinute(me.name, second);
    const { headroom, load } = me.health;
    if (headroom != null && past.at(-1)?.second !== second) {
      const { air, preview } = me.gpuParts;
      past.push({ second, used: 1 - headroom, gpu: [air, preview, Math.max(0, (load?.gpu ?? 0) - air - preview)] });
    }
    this.#byMe.set(me.name, past);
  }

  /** The seconds of the last minute that were recorded, the oldest first. */
  lastMinute(me: string, now: number): LoadSecond[] {
    return (this.#byMe.get(me) ?? []).filter(({ second }) => now - second < SECONDS);
  }
}

/** The mean of the last five seconds; null: nothing was recorded. */
export function recentMean(past: readonly LoadSecond[]): Pick<LoadSecond, "used" | "gpu"> | null {
  const last = past.slice(-5);
  if (!last.length) return null;
  const mean = (of: (second: LoadSecond) => number) => last.reduce((sum, second) => sum + of(second), 0) / last.length;
  return { used: mean((second) => second.used), gpu: [mean(({ gpu }) => gpu[0]), mean(({ gpu }) => gpu[1]), mean(({ gpu }) => gpu[2])] };
}

/** The stretches where something else than the GPU was the fullest part. */
export function beyondGpu(past: readonly LoadSecond[]): LoadSecond[][] {
  const stretches: LoadSecond[][] = [];
  for (const each of past) {
    const gpu = each.gpu.reduce((sum, part) => sum + part, 0);
    if (each.used <= gpu + 0.02) continue;
    const before = stretches.at(-1)?.at(-1);
    if (before && each.second - before.second < GAP) stretches.at(-1)!.push(each);
    else stretches.push([each]);
  }
  return stretches;
}
