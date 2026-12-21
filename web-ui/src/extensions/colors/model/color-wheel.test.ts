import { expect, test } from "vitest";
import type { ParamOf } from "../../../core/params/params.ts";
import { canConnect, colorOf, hsvAfter, hsvAt, hsvOf, placeOf, typedHex } from "./color-wheel.ts";

const colors = (...labels: string[]) => labels.map((label): ParamOf<"color"> => ({ name: label, label, kind: "color", default: [0, 0, 0, 1] }));

test("a colour is the same after the way over the wheel", () => {
  for (const color of [[1, 0, 0], [0.25, 0.15, 0.3], [0.9, 0.3, 0.6], [0, 0.5, 0.2], [0.4, 0.4, 0.4], [0, 0, 0]]) {
    colorOf(hsvOf(color), 1).slice(0, 3).forEach((channel, k) => expect(channel).toBeCloseTo(color[k]));
  }
});

test("a place on the disc is the colour that is shown there", () => {
  const teal = { hue: 0.47, strong: 0.8, bright: 0.6 };
  const back = hsvAt(placeOf(teal), teal);
  expect(back.hue).toBeCloseTo(0.47);
  expect(back.strong).toBeCloseTo(0.8);
  expect(back.bright).toBe(0.6);
});

test("outside the disc it is as strong as it gets, and black gets bright", () => {
  expect(hsvAt({ x: 0.5, y: -1 }, { hue: 0, strong: 0, bright: 0 })).toEqual({ hue: 0, strong: 1, bright: 1 });
});

test("a grey keeps the hue it had, a black its strength too", () => {
  const before = { hue: 0.6, strong: 0.7, bright: 0.9 };
  expect(hsvAfter(before, [0.5, 0.5, 0.5, 1])).toEqual({ hue: 0.6, strong: 0, bright: 0.5 });
  expect(hsvAfter(before, [0, 0, 0, 1])).toEqual({ hue: 0.6, strong: 0.7, bright: 0 });
});

test("a colour is typed with or without #", () => {
  expect(typedHex(" ff8800")).toBe("#ff8800");
  expect(typedHex("#FF8800")).toBe("#FF8800");
  expect(typedHex("#ff88")).toBe(null);
  expect(typedHex("orange")).toBe(null);
});

test("harmonies need colA and another colour with a role", () => {
  expect(canConnect(colors("colA", "colB"))).toBe(true);
  expect(canConnect(colors("colA", "glow"))).toBe(false);
  expect(canConnect(colors("colB", "colC"))).toBe(false);
});
