import type { Cost, FrameRateCap, Me } from "../../generated/index.ts";

/** What a scene costs on its SEL button: a share of the frame's time, short, and in words. */
export interface CostShown {
  /** of the ME's frame period, 0.. (over 1: frames drop) */
  readonly share: number;
  readonly short: string;
  readonly inWords: string;
}

/** The cost of a scene against the frames of `me`; null: it does not run. */
export function costOn(me: Me, cost: Cost | null | undefined, cap: FrameRateCap | undefined): CostShown | null {
  if (!cost?.live) return null;
  const periodMs = me.timing?.periodMs ?? 1000 / 50;
  const slower = cap || cost.fps < 0.9 * (1000 / periodMs);
  return {
    share: frameMs(cost) / periodMs,
    short: `${frameMs(cost).toFixed(1)}${slower ? ` · ${cost.fps.toFixed(0)}/s` : ""}`,
    inWords: `${costInWords(cost)}, waited for the GPU turn ${cost.turnMs.toFixed(1)} ms`,
  };
}

/** A scene's cost in words; empty while it does not run. */
export function costInWords(cost: Cost | null | undefined): string {
  if (!cost?.live) return "";
  const gpu = cost.gpuMs == null ? "not measured" : `${cost.gpuMs.toFixed(2)} ms`;
  const cpu = `max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting`;
  return `${cost.ms.toFixed(2)} ms per frame (${cpu}), GPU ${gpu}, ${cost.fps.toFixed(1)} frames a second`;
}

/** The larger of CPU and GPU time, whichever the frame waits for. */
function frameMs(cost: Cost): number {
  return Math.max(cost.ms, cost.gpuMs ?? 0);
}
