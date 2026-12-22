import { median } from "./robust.ts";

/** One moment on both clocks: the sound's (`AudioContext` seconds) and the page's (`performance.now()` ms). */
export interface ClockPair {
  readonly context: number;
  readonly page: number;
}

/**
 * How far the page's clock is ahead of the sound's, in ms: the median over `pairs` (each pair is off by up to a block of sound,
 * as the sound's clock moves in steps). The camera's frames have the page's clock already, so the microphone's onsets are
 * moved onto it. A constant error here is the same in the claps and the flashes, and cancels.
 */
export function clockOffset(pairs: readonly ClockPair[]): number {
  return median(pairs.map(({ context, page }) => page - context * 1000));
}

/** `context` (the sound's seconds) on the page's clock (ms). */
export function onPageClock(context: number, offset: number): number {
  return context * 1000 + offset;
}
