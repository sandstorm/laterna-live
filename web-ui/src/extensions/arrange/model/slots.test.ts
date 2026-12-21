import { expect, test } from "vitest";
import { movedScenes, placed, type Slots } from "./slots.ts";

const bank = (text: string) => [...text].map((c) => (c === "." ? null : c));
const banks = (...texts: string[]): Slots => texts.map(bank);
const at = (n: number, column: number) => ({ bank: n, column });

test("a free place takes the scene, also from another bank", () => {
  expect(placed(banks("ab..", "...."), { id: "a", from: at(0, 0), to: at(1, 2) })).toEqual(banks(".b..", "..a."));
});

test("in the same bank the others close the gap it left", () => {
  expect(placed(banks("abcd"), { id: "a", from: at(0, 0), to: at(0, 2) })).toEqual(banks("bcad"));
  expect(placed(banks("abcd"), { id: "d", from: at(0, 3), to: at(0, 1) })).toEqual(banks("adbc"));
});

test("a taken place makes room up to the nearest gap, after it or else before it", () => {
  expect(placed(banks("ab.c"), { id: "x", from: null, to: at(0, 0) })).toEqual(banks("xabc"));
  expect(placed(banks(".abc"), { id: "x", from: null, to: at(0, 2) })).toEqual(banks("abxc"));
});

test("a full bank hands its last scene to the next bank with room, around the end", () => {
  expect(placed(banks(".a", "bc"), { id: "x", from: null, to: at(1, 0) })).toEqual(banks("ca", "xb"));
});

test("without any room there is no place for it", () => {
  expect(placed(banks("ab", "cd"), { id: "x", from: null, to: at(0, 0) })).toBe(null);
});

test("out of the banks it leaves a gap; the old banks stay as they were", () => {
  const old = banks("abc");
  expect(placed(old, { id: "b", from: at(0, 1), to: null })).toEqual(banks("a.c"));
  expect(old).toEqual(banks("abc"));
});

test("each scene goes to its new place, the moving one is left out", () => {
  const move = { id: "a", from: at(0, 0), to: at(0, 2) };
  const old = banks("abcd");
  expect(movedScenes(old, placed(old, move)!, move)).toEqual([
    { from: at(0, 1), to: at(0, 0) },
    { from: at(0, 2), to: at(0, 1) },
    { from: at(0, 3), to: at(0, 3) },
  ]);
});

test("a scene in two banks: each of its tiles goes to the nearest place", () => {
  const move = { id: "x", from: null, to: at(1, 0) };
  const old = banks("a...", "a...");
  expect(movedScenes(old, placed(old, move)!, move)).toEqual([
    { from: at(0, 0), to: at(0, 0) },
    { from: at(1, 0), to: at(1, 1) },
  ]);
});
