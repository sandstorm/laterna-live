import { expect, test } from "vitest";
import { beatsOf, GAPS, LastTakes, sameGap } from "./gaps.ts";

test("a gap is said in beats, also one that is not among the choices", () => {
  expect(GAPS.map(beatsOf)).toEqual(["off", "4", "8", "16", "32", "4–16"]);
  expect(beatsOf({ every: 12 })).toBe("12");
});

test("gaps are the same by what they say", () => {
  expect(sameGap({ random: { min: 4, max: 16 } }, GAPS[5])).toBe(true);
  expect(sameGap({ every: 4 }, null)).toBe(false);
});

test("switched on again, an ME takes the way it did last; each its own way", () => {
  const last = new LastTakes();
  last.remember("STAGE", { gap: { every: 4 }, take: "random" });
  last.remember("STAGE", null);
  expect(last.withGap("STAGE", { every: 8 })).toEqual({ gap: { every: 8 }, take: "random" });
  expect(last.withGap("LED", { every: 8 })).toEqual({ gap: { every: 8 }, take: "auto" });
  expect(last.withGap("STAGE", null)).toBe(null);
});
