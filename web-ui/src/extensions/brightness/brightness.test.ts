import { expect, test } from "vitest";
import { apcJob, barNow } from "./brightness.ts";

test("the bar stands where it rests, or as far as it mixes from there", () => {
  expect(barNow({ barRest: 0, transitionPosition: null })).toBe(0);
  expect(barNow({ barRest: 1, transitionPosition: 0.25 })).toBe(0.75);
});

test("the APC's fader moves the transition, with Shift the brightness", () => {
  expect(apcJob({ label: "transition" })).toBe("bar");
  expect(apcJob({ label: "brightness" })).toBe("bright");
});
