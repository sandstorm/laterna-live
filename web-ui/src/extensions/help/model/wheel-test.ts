import type { SpeedEditorInput } from "../../../generated/index.ts";

/**
 * A measurement of the Speed Editor's wheel: from when a key went down (nothing held before) to when the last key came up, what the
 * wheel reported (as it sent it) and what the show made of it (degrees). Turned once around while a key is held, it says how the
 * wheel counts: the numbers to set `spin.rs` by.
 */
export interface WheelTest {
  readonly from: SpeedEditorInput;
  readonly to: SpeedEditorInput;
  /** when it began and when the wheel last reported (ms) */
  readonly began: number;
  readonly last: number;
  /** a key is still held: it goes on */
  readonly running: boolean;
}

/** The test after `input` came at `now` (ms). */
export function tested(test: WheelTest | null, input: SpeedEditorInput, now: number): WheelTest | null {
  const holding = input.held.length > 0;
  if (holding && !test?.running) return { from: input, to: input, began: now, last: now, running: true };
  if (!test?.running) return test;
  const reported = input.reports.count !== test.to.reports.count;
  return { ...test, to: input, last: reported ? now : test.last, running: holding };
}

/** What it measured, in words. */
export function testText(test: WheelTest | null): string {
  if (!test) return "Hold a key, turn the wheel once.";
  const count = test.to.reports.count - test.from.reports.count;
  const sum = test.to.reports.sum - test.from.reports.sum;
  const degrees = test.to.jog - test.from.jog;
  const seconds = ((test.last - test.began) / 1000).toFixed(1);
  return `${degrees}° counted · reports: ${count}, sum ${sum} · ${seconds} s${test.running ? " …" : ""}`;
}
