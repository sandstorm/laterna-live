import { expect, test } from "vitest";
import type { Timeline } from "../../../../generated/index.ts";
import { joined, moved, splitAt } from "./moves.ts";
import { split } from "./placing.ts";
import { clipsOn } from "./tracks.ts";

const STAGE = { me: "STAGE" };
const clip = (id: number, start: number, length: number, scene = "g/a") => ({ id, start, length, scene, fade: 0, fadeOut: 0 });
const timeline = (...clips: ReturnType<typeof clip>[]): Timeline => ({ version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips }] });
const spans = (t: Timeline) => clipsOn(t, STAGE).map(({ id, start, length }) => [id, start, length]);

test("MOVE: from edit to edit, the track closes up and makes room", () => {
  const three = timeline(clip(1, 0, 2), clip(2, 2, 3), clip(3, 5, 1));
  expect(spans(moved(three, 1, 1))).toEqual([[2, 0, 3], [1, 3, 2], [3, 5, 1]]);
  expect(spans(moved(three, 1, 5))).toEqual([[2, 0, 3], [3, 3, 1], [1, 4, 2]]);
  expect(spans(moved(three, 3, -2))).toEqual([[3, 0, 1], [1, 1, 2], [2, 3, 3]]);
  expect(moved(three, 2, 0)).toBe(three);
});

test("SPLIT on a split joins the parts again; a clip of another scene stays apart", () => {
  const keyed = { ...clip(1, 0, 10), keyframes: { size: [{ at: 1, value: 0 }, { at: 7, value: 1 }] } } as never;
  const cut = split(timeline(keyed, clip(3, 10, 2, "g/b")), 1, 4);
  const parts = splitAt(cut, STAGE, 4.01, 0.02)!;
  expect(parts.first.id).toBe(1);
  expect(spans(joined(cut, parts))).toEqual([[1, 0, 10], [3, 10, 2]]);
  expect(splitAt(cut, STAGE, 10, 0.02), "another scene").toBeNull();
  expect(splitAt(timeline(clip(1, 0, 2), clip(2, 2, 2)), STAGE, 2, 0.02), "two clips of one scene that touch are as one cut").not.toBeNull();
});
