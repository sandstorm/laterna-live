import { expect, test } from "vitest";
import type { Clip, Timeline } from "../../../../generated/index.ts";
import { withSourceClip } from "./source-edits.ts";
import { clipsOn, findClip, isRight } from "./tracks.ts";
import { cutNear, rippleDelete, roll, slide, slip, trimEnd, trimStart } from "./trims.ts";

const STAGE = { me: "STAGE" };
const KEY = { me: "STAGE", dsk: 0 };

function clip(id: number, start: number, length: number, more: Partial<Clip> = {}): Clip {
  return { id, start, length, scene: "g/a", fade: 0, fadeOut: 0, ...more };
}

function timeline(...clips: Clip[]): Timeline {
  return { version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips }, { target: KEY, clips: [clip(9, 0, 30)] }] };
}

const spans = (now: Timeline, target = STAGE) => clipsOn(now, target).map(({ id, start, length }) => [id, start, length]);
const three = () => timeline(clip(1, 0, 10), clip(2, 10, 10, { keyframes: { speed: [{ at: 4, value: 1, ease: "line" }] } }), clip(3, 25, 5));

test("a trimmed end moves the clips after it, not the other tracks", () => {
  const now = trimEnd(three(), 1, 2);
  expect(spans(now)).toEqual([[1, 0, 12], [2, 12, 10], [3, 27, 5]]);
  expect(spans(now, KEY)).toEqual([[9, 0, 30]]);
  expect(isRight(now)).toBe(true);
});

test("a trimmed start keeps the clip in place, its keyframes and the clips after it move", () => {
  const now = trimStart(three(), 2, 3);
  expect(spans(now)).toEqual([[1, 0, 10], [2, 10, 7], [3, 22, 5]]);
  expect(findClip(now, 2)?.clip.keyframes?.speed[0].at).toBe(1);
  expect(findClip(trimStart(three(), 2, 50), 2)?.clip.length).toBeCloseTo(0.2);
});

test("a roll moves the cut between two clips, up to a gap", () => {
  expect(spans(roll(three(), 1, 3))).toEqual([[1, 0, 13], [2, 13, 7], [3, 25, 5]]);
  expect(spans(roll(three(), 2, 9))).toEqual([[1, 0, 10], [2, 10, 15], [3, 25, 5]]);
});

test("a slip moves what the clip shows, a slide the clip between its neighbours", () => {
  expect(findClip(slip(three(), 2, 2), 2)?.clip.keyframes?.speed[0].at).toBe(6);
  const slid = slide(three(), 2, 2);
  expect(spans(slid)).toEqual([[1, 0, 12], [2, 12, 10], [3, 25, 5]]);
  expect(spans(slide(three(), 2, 9))).toEqual([[1, 0, 15], [2, 15, 10], [3, 25, 5]]);
  expect(isRight(slid)).toBe(true);
});

test("a ripple delete closes the gap", () => {
  expect(spans(rippleDelete(three(), 1))).toEqual([[2, 0, 10], [3, 15, 5]]);
});

test("the cut nearest the playhead is where the next clip comes in", () => {
  expect(cutNear(three(), STAGE, 9)).toMatchObject({ at: 10, coming: true, clip: { id: 2 } });
  expect(cutNear(three(), STAGE, 29)).toMatchObject({ at: 30, coming: false, clip: { id: 3 } });
});

test("a clip from the source goes in as each edit says", () => {
  const place = { target: STAGE, above: KEY, at: 11 };
  const put = (edit: Parameters<typeof withSourceClip>[2]) => withSourceClip(three(), clip(7, 0, 4), edit, place).timeline;
  expect(spans(put("append"))).toEqual([[1, 0, 10], [2, 10, 10], [3, 25, 5], [7, 30, 4]]);
  expect(spans(put("smartInsert"))).toEqual([[1, 0, 10], [7, 10, 4], [2, 14, 10], [3, 29, 5]]);
  expect(spans(put("rippleOverwrite"))).toEqual([[1, 0, 10], [7, 10, 4], [3, 19, 5]]);
  expect(spans(put("sourceOverwrite")).map(([id, start]) => [id, start])).toEqual([[1, 0], [2, 10], [7, 11], [expect.any(Number), 15], [3, 25]]);
  expect(spans(put("placeOnTop"), KEY).map(([, start, length]) => [start, length])).toEqual([[0, 11], [11, 4], [15, 15]]);
  expect(isRight(put("smartInsert"))).toBe(true);
});
