import { expect, test } from "vitest";
import type { Clip, Keyframe, Param, ParamValue, Timeline } from "../../../../generated/index.ts";
import { findClip } from "../tracks/tracks.ts";
import { followingPreset, keyframeBeside, storingPreset, valueOf, withValue } from "./clip-values.ts";
import { jumps, keyedValue, movingKeyframe, waypoints, withEase, withKeyframe, withoutKeyframe } from "./keyframes.ts";

const speed: Param = { name: "speed", label: "speed", kind: "float", min: 0, max: 10, default: 1 };

function clip(more: Partial<Clip> = {}): Clip {
  return { id: 1, start: 10, length: 8, scene: "g/a", fade: 0, fadeOut: 0, ...more };
}

const keyframe = (at: number, value: ParamValue, ease: Keyframe["ease"] = "line"): Keyframe => ({ at, value, ease });

test("between two keyframes, as the show does it", () => {
  const keyframes = [keyframe(1, 0), keyframe(3, 1, "soft"), keyframe(5, 0, "hold"), keyframe(6, 9)];
  expect([0, 1, 1.5, 3, 4, 5.9, 6, 99].map((at) => keyedValue(keyframes, at))).toEqual([0, 0, 0.25, 1, 0.5, 0, 9, 9]);
  expect(keyedValue(keyframes, 2.9, true)).toBe(0);
  expect(keyedValue([keyframe(0, [0, 1, 0, 1]), keyframe(2, [1, 0, 0, 1])], 1)).toEqual([0.5, 0.5, 0, 1]);
  expect(jumps({ ...speed, kind: "choice", values: [0, 1], labels: [] } as Param)).toBe(true);
});

test("the way for drawing goes through the values, and jumps where they do", () => {
  const keyframes = [keyframe(-2, 0), keyframe(2, 4, "hold"), keyframe(6, 8)];
  expect(waypoints(keyframes, 8).map(({ at, value }) => [at, value])).toEqual([[0, 2], [2, 4], [6, 4], [6, 8], [8, 8]]);
  const soft = waypoints([keyframe(0, 0, "soft"), keyframe(4, 1)], 4);
  for (const { at, value } of soft) expect(value).toBeCloseTo(keyedValue([keyframe(0, 0, "soft"), keyframe(4, 1)], at) as number);
});

test("a value set: for the whole clip, or as a keyframe where the value moves", () => {
  expect(withValue(clip(), "speed", 3, 5).values).toEqual({ speed: 5 });
  const moving = clip({ keyframes: { speed: [keyframe(1, 0), keyframe(5, 9, "hold")] } });
  expect(withValue(moving, "speed", 3, 5).keyframes?.speed).toEqual([keyframe(1, 0), keyframe(3, 5, "soft"), keyframe(5, 9, "hold")]);
  expect(withKeyframe(moving, "speed", 5.01, 2).keyframes?.speed[1]).toEqual(keyframe(5, 2, "hold"));
});

test("a keyframe removed; after the last one the value stays", () => {
  const two = clip({ keyframes: { speed: [keyframe(1, 3), keyframe(5, 9)] } });
  const one = withoutKeyframe(two, "speed", 5);
  expect(one.keyframes?.speed).toEqual([keyframe(1, 3)]);
  expect(withoutKeyframe(one, "speed", 1)).toMatchObject({ keyframes: {}, values: { speed: 3 } });
  expect(withoutKeyframe(two, "speed", 3)).toBe(two);
});

test("a keyframe moved past another one, and onto it", () => {
  const two = clip({ keyframes: { speed: [keyframe(1, 3, "hold"), keyframe(5, 9)] } });
  expect(movingKeyframe(two, "speed", { from: 1, at: 7, value: 4 }).keyframes?.speed).toEqual([keyframe(5, 9), keyframe(7, 4, "hold")]);
  expect(movingKeyframe(two, "speed", { from: 1, at: 5 }).keyframes?.speed).toEqual([keyframe(5, 3, "hold")]);
  expect(movingKeyframe(two, "speed", { from: 3, at: 5 })).toBe(two);
  expect(withEase(two, "speed", 5, "soft").keyframes?.speed[1].ease).toBe("soft");
});

function followed(): Timeline {
  const beat = { mode: "beat", curve: "sine", beats: 4, from: 0, to: 1, soft: false } as never;
  const presets = { "g/a": { 2: { values: { speed: 3 }, animations: { speed: beat, size: beat } } } };
  return { version: 1, songs: [], presets, tracks: [{ target: { me: "LED" }, clips: [clip({ preset: 2 })] }] };
}

test("a clip follows its preset but for what it sets itself", () => {
  const now = followed();
  expect(valueOf(now, clip({ preset: 2 }), speed, 0)).toBe(3);
  expect(valueOf(now, clip({ preset: 2, values: { speed: 7 } }), speed, 0)).toBe(7);
  expect(valueOf(now, clip({ preset: 5 }), speed, 0)).toBe(1);
  const own = clip({ preset: 2, values: { speed: 7, size: 1 }, keyframes: { speed: [keyframe(0, 0)] } });
  expect(followingPreset(own, "speed")).toMatchObject({ values: { size: 1 }, keyframes: {} });
});

test("the clip's values stored as a preset, which it follows then", () => {
  const before = followed();
  before.tracks[0].clips[0].values = { speed: 7 };
  const now = storingPreset(before, 1, { slot: 4, params: [speed], at: 0 });
  expect(now.presets["g/a"][4].values).toEqual({ speed: 7 });
  expect(Object.keys(now.presets["g/a"][4].animations!)).toEqual(["size"]);
  expect(findClip(now, 1)?.clip).toMatchObject({ preset: 4, values: {} });
});

test("to the next keyframe, also into another clip of the scene", () => {
  const keyframes = { speed: [keyframe(1, 0), keyframe(5, 9), keyframe(50, 9)] };
  const now = followed();
  now.tracks[0].clips = [clip({ keyframes }), clip({ id: 2, start: 30, keyframes }), clip({ id: 3, start: 20, scene: "g/b", keyframes })];
  expect(keyframeBeside(now, 1, "speed", { time: 11, by: 1 })).toEqual({ clip: 1, time: 15 });
  expect(keyframeBeside(now, 1, "speed", { time: 15, by: 1 })).toEqual({ clip: 2, time: 31 });
  expect(keyframeBeside(now, 1, "speed", { time: 15, by: -1 })).toEqual({ clip: 1, time: 11 });
  expect(keyframeBeside(now, 1, "speed", { time: 11, by: -1 })).toBeUndefined();
});

test("smooth: a curve through the keyframes, the same numbers as the show's (keyframes.rs)", () => {
  const keyframes: Keyframe[] = [[0, 0], [1, 2], [3, 1], [3.5, 4]].map(([at, value]) => ({ at, value, ease: "smooth" }));
  expect(keyedValue(keyframes, 2)).toBeCloseTo(1.3833333333, 9);
  for (const { at, value } of keyframes) expect(keyedValue(keyframes, at)).toBeCloseTo(value as number, 12);
  expect(keyedValue([{ at: 0, value: [0, 2], ease: "smooth" }, { at: 2, value: [2, 0], ease: "smooth" }], 1)).toEqual([1, 1]);
  const drawn = waypoints(keyframes, 3.5);
  expect(drawn.length, "drawn in pieces").toBeGreaterThan(20);
});
