import { expect, test } from "vitest";
import { angleTowards, boxAround, cornerAt, movedTo, resizedTo, rounded, turnedTo, wholeFor, type Section } from "./section.ts";
import { linesOf, snapAngle, snapMoved, snapPoint } from "./snap.ts";

const surface = { width: 4000, height: 2000 };
const straight: Section = { x: 1000, y: 500, width: 1600, height: 900, angle: 0 };
const upright: Section = { ...straight, angle: 90 };

test("turned by 90 degrees its top left corner is at the top right", () => {
  const { x, y } = cornerAt(upright, { right: false, bottom: false });
  expect([Math.round(x), Math.round(y)]).toEqual([1450, -300]);
  const { left, right, top, bottom } = boxAround(upright);
  expect([left, right, top, bottom].map(Math.round)).toEqual([550, 1450, -300, 1300]);
});

test("a corner that is pulled keeps the opposite one and the proportions, at any angle", () => {
  for (const angle of [0, 30, 90, 217]) {
    const section = { ...straight, angle };
    const corner = { right: true, bottom: true };
    const fixed = cornerAt(section, { right: false, bottom: false });
    const pulled = resizedTo(section, corner, cornerAt({ ...section, width: 800, height: 450 }, corner));
    const after = cornerAt(pulled, { right: false, bottom: false });
    expect([after.x, after.y].map(Math.round)).toEqual([fixed.x, fixed.y].map(Math.round));
    expect(pulled.width / pulled.height).toBeCloseTo(16 / 9);
    expect(pulled.width).toBeCloseTo(1200);
  }
});

test("pulled past the opposite corner it stays small instead of turning over", () => {
  const { width, height } = resizedTo(straight, { right: true, bottom: true }, { x: -5000, y: -5000 });
  expect(height).toBeCloseTo(16);
  expect(width).toBeGreaterThan(16);
});

test("without a section an output shows all of the surface", () => {
  expect(wholeFor(surface, { width: 1000, height: 1000 })).toEqual({ x: 2000, y: 1000, width: 4000, height: 4000, angle: 0 });
});

test("its centre stays on the surface", () => {
  expect(movedTo(straight, { x: -50, y: 9000 }, surface)).toMatchObject({ x: 0, y: 2000 });
});

test("the handle over its top turns it", () => {
  expect(angleTowards(straight, { x: 1000, y: 0 })).toBe(0);
  expect(angleTowards(straight, { x: 2000, y: 500 })).toBe(90);
  expect(turnedTo(straight, -90).angle).toBe(270);
  expect(rounded(turnedTo(straight, 359.99)).angle).toBe(0);
  expect([snapAngle(43), snapAngle(-91), snapAngle(20)]).toEqual([45, -90, 20]);
});

test("a section snaps to its neighbour and to the surface's edge", () => {
  const lines = linesOf(surface, [straight]);
  const { to, on } = snapMoved({ ...straight, x: 2610, y: 440 }, lines, { surface, near: 20 });
  expect(to).toMatchObject({ x: 2600, y: 450 });
  expect(on).toEqual({ x: [1800], y: [0] });
  expect(snapMoved({ ...straight, x: 2700 }, lines, { surface, near: 20 }).to.x).toBe(2700);
  expect(snapPoint({ x: 3990, y: 1985 }, lines, 20).to).toEqual({ x: 4000, y: 1985 });
});
