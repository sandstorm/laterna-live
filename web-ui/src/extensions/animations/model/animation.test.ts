import { expect, test } from "vitest";
import type { Animation, Param } from "../../../generated/index.ts";
import { animationText, curvesFor, hasEnds, inMode, movesFor, startingEnds, steps } from "./animation.ts";

const speed: Param = { name: "speed", label: "speed", kind: "float", min: 0, max: 2, default: 1 };
const count: Param = { name: "count", label: "count", kind: "float", min: null, max: null, default: 3 };
const colA: Param = { name: "colA", label: "colA", kind: "color", default: [1, 0, 0, 1] };
const sine: Animation = { mode: "beat", curve: "sine", beats: 4, from: 0.5, to: 2, soft: true };

test("a new animation goes from where the value stands to the farther end", () => {
  expect(startingEnds(speed, 0.4)).toEqual({ from: 0.4, to: 2 });
  expect(startingEnds(speed, 1.6)).toEqual({ from: 1.6, to: 0 });
  expect(startingEnds(count, 3)).toEqual({ from: 3, to: 6 });
  expect(startingEnds(count, 0)).toEqual({ from: 0, to: 1 });
  expect(startingEnds(count, -4)).toEqual({ from: -4, to: 1 });
});

test("a colour goes to its opposite and keeps its alpha", () => {
  expect(startingEnds(colA, [1, 0.25, 0, 0.5])).toEqual({ from: [1, 0.25, 0, 0.5], to: [0, 0.75, 1, 0.5] });
});

test("another mode keeps the ends", () => {
  expect(inMode("audio", sine, speed, 1)).toEqual({ mode: "audio", band: "bass", each: "level", from: 0.5, to: 2, soft: true });
  expect(inMode("fixed", sine, speed, 1)).toBe(null);
  expect(inMode("beat", null, colA, [1, 1, 1, 1])).toMatchObject({ curve: "randomColor", beats: 1, soft: false });
});

test("the button says what a value follows", () => {
  expect(animationText(sine)).toBe("♩ sine · 4");
  expect(animationText({ ...sine, curve: "randomColor", beats: 0.5 })).toBe("♩ any colour · 1/2");
  const sound = { mode: "audio", band: "mid", from: 0, to: 1, soft: false } as const;
  expect(animationText({ ...sound, each: "level" })).toBe("≋ mid");
  expect(animationText({ ...sound, each: "switch" })).toBe("≋ mid · switch");
  expect(animationText({ ...sound, each: "randomColor" })).toBe("≋ mid · random");
});

test("only what jumps is hard or soft, and any colour has no ends", () => {
  expect([steps(sine), hasEnds(sine)]).toEqual([false, true]);
  expect([steps({ ...sine, curve: "random" }), hasEnds({ ...sine, curve: "randomColor" })]).toEqual([true, false]);
});

test("any colour is offered for colours only", () => {
  expect(curvesFor(speed).map(([curve]) => curve)).not.toContain("randomColor");
  expect(curvesFor(colA).map(([curve]) => curve)).toContain("randomColor");
  expect(movesFor(speed)).toHaveLength(3);
  expect(movesFor(colA)).toHaveLength(4);
});
