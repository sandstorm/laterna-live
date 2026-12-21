import { expect, test } from "vitest";
import { fitted, sideBySide } from "./arrange.ts";

const hd = { width: 1920, height: 1080 };
const upright = { width: 1080, height: 1920 };

test("side by side, each pixel for pixel", () => {
  const { size, sections } = sideBySide([
    { key: "a", display: hd, section: { x: 0, y: 0, width: 10, height: 10, angle: 45 } },
    { key: "b", display: upright, section: { x: 0, y: 0, width: 10, height: 10, angle: 0 } },
  ]);
  expect(size).toEqual({ width: 3000, height: 1920 });
  expect(sections.get("a")).toEqual({ x: 960, y: 960, ...hd, angle: 0 });
  expect(sections.get("b")).toEqual({ x: 2460, y: 960, ...upright, angle: 0 });
});

test("the surface as large as its sections", () => {
  const { size, sections } = fitted([
    { key: "a", display: hd, section: { x: 1160, y: 640, ...hd, angle: 0 } },
    { key: "b", display: hd, section: { x: 3000, y: 1000, ...hd, angle: 90 } },
  ]);
  expect(size).toEqual({ width: 3340, height: 1920 });
  expect(sections.get("a")).toEqual({ x: 960, y: 600, ...hd, angle: 0 });
});
