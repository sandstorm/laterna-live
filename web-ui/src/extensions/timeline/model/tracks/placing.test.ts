import { expect, test } from "vitest";
import type { Clip, Timeline } from "../../../../generated/index.ts";
import { valueOf } from "../values/clip-values.ts";
import { applied, edits } from "./edits.ts";
import { split, startingAt, withClip, withoutClip } from "./placing.ts";
import { clipsOn, findClip, isRight } from "./tracks.ts";

const STAGE = { me: "STAGE" };
const KEY = { me: "STAGE", dsk: 0 };

function clip(id: number, start: number, length: number, more: Partial<Clip> = {}): Clip {
  return { id, start, length, scene: "g/a", fade: 0, fadeOut: 0, ...more };
}

function timeline(...clips: Clip[]): Timeline {
  return { version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips }] };
}

const spans = (now: Timeline, target = STAGE) => clipsOn(now, target).map(({ id, start, length }) => [id, start, length]);

test("a clip put over its neighbours trims both", () => {
  const now = withClip(timeline(clip(1, 0, 10), clip(2, 10, 10)), STAGE, clip(3, 8, 4));
  expect(spans(now)).toEqual([[1, 0, 8], [3, 8, 4], [2, 12, 8]]);
});

test("one that is covered is gone", () => {
  expect(spans(withClip(timeline(clip(1, 2, 2), clip(2, 6, 2)), STAGE, clip(3, 1, 8)))).toEqual([[3, 1, 8]]);
});

test("one in the middle of another splits it, always into the same clips", () => {
  const before = timeline(clip(1, 0, 10));
  const now = withClip(before, STAGE, clip(2, 4, 2));
  const [first, , second] = clipsOn(now, STAGE);
  expect([first.id, first.length, second.start, second.length]).toEqual([1, 4, 6, 4]);
  expect(clipsOn(withClip(before, STAGE, clip(2, 5, 2)), STAGE)[2].id).toBe(second.id);
});

test("a rest too short to see is gone, and nothing is left overlapping", () => {
  const now = withClip(timeline(clip(1, 0, 10.0005), clip(2, 13.9995, 4)), STAGE, clip(3, 0.0005, 13.9992));
  expect(clipsOn(now, STAGE).map(({ id }) => id)).toEqual([3, 2]);
  expect(isRight(now)).toBe(true);
});

test("a trimmed clip's fade is never longer than it", () => {
  const now = withClip(timeline(clip(1, 0, 10, { fade: 6 })), STAGE, clip(2, 3, 10));
  expect(clipsOn(now, STAGE)[0]).toMatchObject({ length: 3, fade: 3 });
});

test("another clip over its end cuts it off; what is left after one keeps its way out", () => {
  const now = withClip(timeline(clip(1, 0, 10, { fadeOut: 2 })), STAGE, clip(2, 3, 2));
  expect(clipsOn(now, STAGE).map(({ start, fadeOut }) => [start, fadeOut])).toEqual([[0, 0], [3, 0], [5, 2]]);
});

test("to another track: gone from its own, the clips there make room", () => {
  const before = withClip(timeline(clip(1, 0, 10)), KEY, clip(2, 0, 10));
  const now = withClip(before, KEY, clip(1, 5, 10));
  expect([spans(now), clipsOn(now, KEY).map(({ id, start, length }) => [id, start, length])]).toEqual([[], [[2, 0, 5], [1, 5, 10]]]);
});

test("a clip that starts later keeps its keyframes where they are in the timeline", () => {
  const speed = [{ at: 1, value: 0, ease: "line" as const }, { at: 9, value: 8, ease: "line" as const }];
  const trimmed = startingAt(clip(1, 10, 10, { keyframes: { speed }, fade: 2 }), 13);
  expect(trimmed).toMatchObject({ start: 13, length: 7, fade: 0, keyframes: { speed: [{ at: -2 }, { at: 6 }] } });
  expect(startingAt(trimmed, 10)).toMatchObject({ start: 10, length: 10, keyframes: { speed } });
});

test("split between two keyframes: the value goes on as before", () => {
  const param = { name: "speed", label: "speed", kind: "float", min: 0, max: 8, default: 0 } as const;
  const speed = [{ at: 1, value: 0, ease: "soft" as const }, { at: 9, value: 8, ease: "line" as const }];
  const before = timeline(clip(1, 10, 10, { keyframes: { speed } }));
  const now = split(before, 1, 14);
  const [first, second] = clipsOn(now, STAGE);
  expect(spans(now)).toEqual([[1, 10, 4], [second.id, 14, 6]]);
  const whole = clipsOn(before, STAGE)[0];
  for (const time of [10, 12, 13.9]) expect(valueOf(now, first, param, time - 10)).toBeCloseTo(valueOf(before, whole, param, time - 10) as number);
  for (const time of [14, 17, 20]) expect(valueOf(now, second, param, time - 14)).toBeCloseTo(valueOf(before, whole, param, time - 10) as number);
  expect(split(before, 1, 10)).toBe(before);
  expect(split(before, 1, 25)).toBe(before);
});

test("the edits are every record that changed, and make the one timeline of the other, both ways", () => {
  const before = { ...timeline(clip(1, 0, 10), clip(2, 10, 5), clip(3, 40, 5)), presets: { "g/a": { 1: { values: { speed: 1 } } } } };
  const cut = withClip(withoutClip(before, 2), KEY, clip(1, 3, 10));
  const after = { ...withClip(cut, STAGE, clip(4, 42, 1)), presets: { "g/a": { 2: { values: {} } } } };
  const list = edits(before, after);
  expect(list.map((edit) => ("clip" in edit ? `put ${edit.clip.id}` : edit.do)).slice(0, 4)).toEqual(["removeClip", "put 3", "put 4", `put ${clipsOn(after, STAGE)[2].id}`]);
  expect(edits(applied(before, list), after)).toEqual([]);
  expect(edits(applied(after, edits(after, before)), before)).toEqual([]);
  expect(isRight(applied(before, list))).toBe(true);
});

test("what is empty is the same as what is not there: the show leaves it out", () => {
  expect(edits(timeline(clip(1, 0, 10)), timeline(clip(1, 0, 10, { keyframes: {}, values: {} })))).toEqual([]);
});

test("a clip is found by its number, on whatever track", () => {
  const now = withClip(timeline(clip(1, 0, 10)), KEY, clip(2, 0, 10));
  expect(findClip(now, 2)?.target).toEqual(KEY);
  expect(findClip(now, 7)).toBe(null);
});
