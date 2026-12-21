import { expect, test } from "vitest";
import type { Clip, Timeline } from "../../../../generated/index.ts";
import { applied, edits } from "../tracks/edits.ts";
import { clipsOn, findClip, isRight } from "../tracks/tracks.ts";
import { draggedClip, draggedScene, gripOf, withNewClip, type ClipPart } from "./clip-drag.ts";
import { draggedKeyframe } from "./keyframe-drag.ts";
import type { Magnet } from "./magnet.ts";

const STAGE = { me: "STAGE" };
const LED = { me: "LED" };
const OFF: Magnet = { reach: 0, playhead: 0, seconds: false };
const ON: Magnet = { reach: 0.5, playhead: 33, seconds: false };

function clip(id: number, start: number, length: number, more: Partial<Clip> = {}): Clip {
  return { id, start, length, scene: "g/a", fade: 0, fadeOut: 0, ...more };
}

function show(): Timeline {
  return { version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips: [clip(1, 0, 10), clip(2, 10, 10, { fade: 2 })] }, { target: LED, clips: [clip(3, 5, 10)] }] };
}

/** Clip `id` pressed at `from` and dragged to `to`. */
function drag(id: number, part: ClipPart, from: number, { magnet = OFF, ...to }: { time: number; target?: typeof STAGE; magnet?: Magnet }) {
  const before = show();
  const dragged = draggedClip(before, gripOf(findClip(before, id)!.clip, part, from), to, magnet);
  // (what the show gets makes the same of what it has, and it is right)
  const there = applied(before, edits(before, dragged.timeline));
  expect(isRight(there)).toBe(true);
  expect(edits(there, dragged.timeline)).toEqual([]);
  return { ...dragged, spans: (target = STAGE) => clipsOn(dragged.timeline, target).map(({ id, start, length }) => [id, start, length]) };
}

test("moved from where it is held", () => {
  expect(drag(2, "body", 14, { time: 11 }).spans()).toEqual([[1, 0, 7], [2, 7, 10]]);
  expect(drag(2, "body", 14, { time: -5 }).spans()).toEqual([[2, 0, 10]]);
});

test("moved to another track", () => {
  const { spans } = drag(1, "body", 1, { time: 11, target: LED });
  expect([spans(), spans(LED)]).toEqual([[[2, 10, 10]], [[3, 5, 5], [1, 10, 10]]]);
});

test("trimmed at both ends; its neighbour gives way", () => {
  expect(drag(1, "end", 10, { time: 13 }).spans()).toEqual([[1, 0, 13], [2, 13, 7]]);
  expect(drag(1, "end", 10, { time: -3 }).spans()).toEqual([[1, 0, 0.2], [2, 10, 10]]);
  expect(drag(2, "start", 10, { time: 6 }).spans()).toEqual([[1, 0, 6], [2, 6, 14]]);
  const [, second] = drag(2, "start", 10, { time: 90 }).spans();
  expect(second[1]).toBeCloseTo(19.8);
});

test("the fade stays within the clip", () => {
  const fade = (time: number) => findClip(drag(2, "fade", 12, { time }).timeline, 2)!.clip.fade;
  expect([fade(15), fade(5), fade(99)]).toEqual([5, 0, 10]);
});

test("it goes out as long as it is dragged from its end, never into the way in", () => {
  const out = (time: number) => findClip(drag(2, "fadeOut", 20, { time }).timeline, 2)!.clip.fadeOut;
  expect([out(17), out(25), out(0)]).toEqual([3, 0, 8]);
});

test("a clip in several pieces is right in each of them: fades within, keyframes in order", () => {
  const before = show();
  Object.assign(findClip(before, 2)!.clip, { fade: 9, keyframes: { speed: [1, 4, 9].map((at) => ({ at, value: at, ease: "line" })) } });
  for (const time of [10.05, 12, 14.0004, 19.9995]) {
    for (const part of ["body", "start", "end"] as const) {
      const { timeline } = draggedClip(before, { clip: 3, part, offset: 0 }, { time, target: STAGE }, OFF);
      expect(isRight(timeline)).toBe(true);
    }
  }
  const onto = draggedKeyframe(before, { clip: 2, name: "speed", from: 1 }, { time: 14 }, OFF);
  expect(isRight(onto.timeline)).toBe(true);
});

test("an edge attracts the nearer end", () => {
  expect(drag(3, "body", 5, { time: 10.3, magnet: ON })).toMatchObject({ line: 10 });
  const byEnd = drag(3, "body", 5, { time: 22.8, magnet: ON });
  expect([byEnd.line, findClip(byEnd.timeline, 3)?.clip.start]).toEqual([33, 23]);
  expect(drag(3, "body", 5, { time: 15.2, magnet: { ...ON, seconds: true } }).line).toBe(15);
  expect(drag(3, "body", 5, { time: 16, magnet: ON }).line).toBe(null);
});

test("a scene dragged into a track brings its presets, once", () => {
  const scene = { scene: "g/b", presets: { 3: { values: { speed: 2 } }, 5: { values: {} } } };
  const { timeline } = draggedScene(show(), 9, scene, { to: { time: 8, target: LED }, magnet: OFF });
  expect(clipsOn(timeline, LED).map(({ id, start, length }) => [id, start, length])).toEqual([[3, 5, 3], [9, 8, 8]]);
  expect([findClip(timeline, 9)?.clip.preset, timeline.presets]).toEqual([3, { "g/b": scene.presets }]);
  const again = draggedScene(timeline, 10, { scene: "g/b", presets: {} }, { to: { time: 30, target: LED }, magnet: OFF });
  expect(again.timeline.presets).toEqual(timeline.presets);
  expect(draggedScene(timeline, 10, scene, { to: { time: 30 }, magnet: OFF }).timeline).toBe(timeline);
});

test("a new clip fills an empty place, over another one it takes its full length", () => {
  const scene = { scene: "g/b", presets: {}, preset: 2 };
  const before = show();
  expect(findClip(withNewClip(before, 9, scene, { time: 2, target: LED }), 9)?.clip).toMatchObject({ start: 2, length: 3, preset: 2 });
  expect(findClip(withNewClip(before, 9, scene, { time: 7, target: LED }), 9)?.clip).toMatchObject({ start: 7, length: 8 });
});

test("a keyframe dragged in time and value stays in its clip", () => {
  const before = show();
  const speed = [{ at: 1, value: 0, ease: "soft" as const }, { at: 5, value: 1, ease: "hold" as const }];
  findClip(before, 2)!.clip.keyframes = { speed, size: [{ at: 7, value: 0, ease: "soft" }] };
  const grip = { clip: 2, name: "speed", from: 5 };
  const keyframes = (now: Timeline) => findClip(now, 2)?.clip.keyframes?.speed.map(({ at, value }) => [at, value]);
  const free = draggedKeyframe(before, grip, { time: 13, value: 0.4 }, OFF);
  expect([keyframes(free.timeline), free.at]).toEqual([[[1, 0], [3, 0.4]], 3]);
  expect(draggedKeyframe(before, grip, { time: 17.2 }, ON)).toMatchObject({ line: 17, at: 7 });
  expect(draggedKeyframe(before, grip, { time: 50 }, OFF)).toMatchObject({ at: 10, line: null });
  expect(draggedKeyframe(before, grip, { time: 0 }, OFF)).toMatchObject({ at: 0 });
});
