import { expect, test } from "vitest";
import type { Param } from "../../generated/index.ts";
import { isRandomized } from "./pinning.ts";

test("what the dice change can be pinned: numbers and points with a range, colours", () => {
  const param = (more: object) => ({ name: "x", label: "x", default: 0, ...more }) as Param;
  expect(isRandomized(param({ kind: "float", min: 0, max: 1 }))).toBe(true);
  expect(isRandomized(param({ kind: "float", min: null, max: null }))).toBe(false);
  expect(isRandomized(param({ kind: "color" }))).toBe(true);
  expect(isRandomized(param({ kind: "point", min: [0, 0], max: [1, 1] }))).toBe(true);
  expect(isRandomized(param({ kind: "bool" }))).toBe(false);
});
