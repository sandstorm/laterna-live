import { expect, test } from "vitest";
import type { Clip, Song, Timeline } from "../../../../generated/index.ts";
import { defaultDissolve, editNear, editOf, editsOn, longestDissolve, measured, seenFrom, smoothCut, stepAt, withDissolve, withFittingDissolves } from "./dissolves.ts";
import { split, withClip } from "./placing.ts";
import { clipsOn, isRight } from "./tracks.ts";

const STAGE = { me: "STAGE" };
const KEY = { me: "STAGE", dsk: 0 };

function clip(id: number, start: number, length: number, more: Partial<Clip> = {}): Clip {
  return { id, start, length, scene: "g/a", fade: 0, fadeOut: 0, ...more };
}

function timeline(...clips: Clip[]): Timeline {
  return { version: 2, songs: [], presets: {}, tracks: [{ target: STAGE, clips }] };
}

const song: Song = { id: 1, file: "a.wav", start: 0, from: 0, length: 60, grid: { bpm: 120, first: 0, pins: [] }, parts: [] };
const dissolves = (now: Timeline) => clipsOn(now, STAGE).map((each) => each.dissolve ?? 0);

test("the edits of a track: clips that follow one another without a gap", () => {
  const now = timeline(clip(1, 0, 4), clip(2, 4, 4), clip(3, 9, 4), clip(4, 13, 2));
  expect(editsOn(now, STAGE).map(({ before, clip }) => [before.id, clip.id])).toEqual([[1, 2], [3, 4]]);
  expect(editNear(now, [STAGE, KEY], 10)?.clip.id).toBe(4);
  expect(editNear(now, [STAGE], 10, (edit) => edit.clip.id === 2)?.clip.id).toBe(2);
  expect(editNear(now, [KEY], 10)).toBeNull();
});

test("a dissolve on an edit: centred on it, no fades there, as long as both clips allow", () => {
  const now = timeline(clip(1, 0, 4, { fadeOut: 1 }), clip(2, 4, 3, { fade: 1 }));
  const edit = editOf(now, 2)!;
  const dissolved = withDissolve(now, edit, 2);
  const [first, second] = clipsOn(dissolved, STAGE);
  expect([first.fadeOut, second.fade, second.dissolve, seenFrom(second)]).toEqual([0, 0, 2, 3]);
  expect(isRight(dissolved)).toBe(true);
  expect(dissolves(withDissolve(now, edit, 20))).toEqual([0, 6]);
  expect(clipsOn(withDissolve(dissolved, editOf(dissolved, 2)!, 0), STAGE)[1]).not.toHaveProperty("dissolve");
});

test("two dissolves share the clip between them", () => {
  const now = timeline(clip(1, 0, 4), clip(2, 4, 2, { dissolve: 2 }), clip(3, 6, 4));
  expect(longestDissolve(now, editOf(now, 3)!)).toBe(2);
  expect(dissolves(withDissolve(now, editOf(now, 3)!, 3))).toEqual([0, 2, 2]);
});

test("moved away from the edit, a clip takes its dissolve along; made shorter, it shortens it", () => {
  const now = timeline(clip(1, 0, 4), clip(2, 4, 4, { dissolve: 2 }));
  expect(isRight(timeline(clip(1, 0, 3), clip(2, 4, 4, { dissolve: 2 })))).toBe(false);
  const moved = withFittingDissolves(withClip(now, STAGE, clip(2, 5, 4, { dissolve: 2 })));
  expect([dissolves(moved), isRight(moved)]).toEqual([[0, 0], true]);
  const shorter = withFittingDissolves(withClip(now, STAGE, clip(1, 0.5, 3.5)));
  expect(dissolves(shorter)).toEqual([0, 2]);
  const tiny = withFittingDissolves(timeline(clip(1, 0, 0.5), clip(2, 0.5, 4, { dissolve: 2 })));
  expect(dissolves(tiny)).toEqual([0, 1]);
  expect(withFittingDissolves(timeline(clip(1, 0, 4)))).toEqual(timeline(clip(1, 0, 4)));
});

test("a clip split keeps its dissolve at its start, the second part has none", () => {
  const now = split(timeline(clip(1, 0, 4), clip(2, 4, 4, { dissolve: 2 })), 2, 6);
  expect(dissolves(now)).toEqual([0, 2, 0]);
});

test("lengths: in quarter beats under a song when snapping, else in frames", () => {
  const now = timeline(clip(1, 0, 4), clip(2, 4, 4));
  const edit = editOf(now, 2)!;
  const snapping = { snaps: true, frameRate: 50 };
  const free = { snaps: false, frameRate: 50 };
  const underSong = { ...now, songs: [song] };
  expect([defaultDissolve(underSong, edit, snapping), defaultDissolve(underSong, edit, free), defaultDissolve(now, edit, snapping)]).toEqual([0.5, 1, 1]);
  expect([stepAt(underSong, edit, snapping), stepAt(underSong, edit, free)]).toEqual([0.125, 0.02]);
  expect(measured(underSong, edit, 0.3, snapping)).toBe(0.25);
  expect(measured(underSong, edit, 0.01, snapping)).toBe(0.125);
  expect(measured(now, edit, 0.311, free)).toBeCloseTo(0.32);
  expect(smoothCut(free)).toBe(0.04);
});
