import { expect, test } from "vitest";
import { sideBySide } from "./arrange.ts";

const hd = { width: 1920, height: 1080 };
const upright = { width: 1080, height: 1920 };

test("side by side, each pixel for pixel, in the middle of the picture", () => {
  const sections = sideBySide([{ key: "a", display: hd }, { key: "b", display: upright }], { width: 4000, height: 2000 });
  expect(sections.get("a")).toEqual({ x: 1460, y: 1000, ...hd, angle: 0 });
  expect(sections.get("b")).toEqual({ x: 2960, y: 1000, ...upright, angle: 0 });
});

test("made smaller alike where they do not fit: the picture keeps its size", () => {
  const sections = sideBySide([{ key: "a", display: hd }, { key: "b", display: hd }], { width: 1920, height: 1080 });
  expect(sections.get("a")).toEqual({ x: 480, y: 540, width: 960, height: 540, angle: 0 });
  expect(sections.get("b")).toEqual({ x: 1440, y: 540, width: 960, height: 540, angle: 0 });
});
