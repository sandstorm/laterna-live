import { expect, test } from "vitest";
import type { Command } from "../../../generated/index.ts";
import { SCRUB_EVERY_MS, ScrubSender } from "./scrub-sender.ts";

/** A sender on a clock moved by hand. */
function sender() {
  const sent: Command[] = [];
  const timers: { due: number; run: () => void }[] = [];
  let now = 1000;
  const scrub = new ScrubSender({ send: (command) => sent.push(command), now: () => now, later: (run, ms) => timers.push({ due: now + ms, run }) });
  const pass = (ms: number) => {
    const until = now + ms;
    for (let due = timers.find((timer) => timer.due <= until); due; due = timers.find((timer) => timer.due <= until)) {
      timers.splice(timers.indexOf(due), 1);
      now = due.due;
      due.run();
    }
    now = until;
  };
  return { scrub, sent, pass };
}

test("the first move goes at once, with the moment it was there (s)", () => {
  const { scrub, sent } = sender();
  scrub.moved("g/show", 12.5);
  expect(sent).toEqual([{ timeline: "g/show", do: "scrub", at: 12.5, moment: 1 }]);
});

test("a drag that moves every 4 ms is said every 20 ms: its latest place, when it was there", () => {
  const { scrub, sent, pass } = sender();
  for (let k = 0; k < 50; k++) {
    scrub.moved("g/show", 10 + k * 0.004);
    pass(4);
  }
  pass(100);
  expect(sent.length).toBeGreaterThanOrEqual(10);
  expect(sent.length).toBeLessThanOrEqual(200 / SCRUB_EVERY_MS + 1);
  const last = sent.at(-1) as { at: number; moment: number };
  expect(last.at).toBeCloseTo(10 + 49 * 0.004);
  expect(last.moment).toBeCloseTo(1 + (49 * 4) / 1000);
  const moments = sent.map((command) => (command as { moment: number }).moment);
  expect(moments.every((moment, k) => k === 0 || moment - moments[k - 1] >= (SCRUB_EVERY_MS - 4) / 1000)).toBe(true);
});

test("nothing is said while the playhead stands", () => {
  const { scrub, sent, pass } = sender();
  scrub.moved("g/show", 3);
  pass(1000);
  expect(sent).toHaveLength(1);
  scrub.moved("g/show", 4);
  expect(sent).toHaveLength(2);
});
