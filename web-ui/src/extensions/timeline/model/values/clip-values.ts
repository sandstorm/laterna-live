import type { Clip, Param, ParamValue, Preset, Timeline } from "../../../../generated/index.ts";
import { withPreset } from "../tracks/edits.ts";
import { withClip } from "../tracks/placing.ts";
import { clipsOn, findClip } from "../tracks/tracks.ts";
import { isInside, jumps, keyedValue, keyframesOf, withKeyframe } from "./keyframes.ts";

/** The preset the clip follows. */
export function presetOf(timeline: Timeline, clip: Clip): Preset | undefined {
  return clip.preset === undefined ? undefined : timeline.presets[clip.scene]?.[clip.preset];
}

/** The clip sets the value itself, it does not follow its preset with it. */
export function setsItself(clip: Clip, name: string): boolean {
  return clip.values?.[name] !== undefined || keyframesOf(clip, name).length > 0;
}

/** A value of the clip, `at` seconds after its start: its keyframes', else its own, its preset's, the scene's default. */
export function valueOf(timeline: Timeline, clip: Clip, param: Param, at: number): ParamValue {
  const keyframes = keyframesOf(clip, param.name);
  if (keyframes.length) return keyedValue(keyframes, at, jumps(param));
  return clip.values?.[param.name] ?? presetOf(timeline, clip)?.values[param.name] ?? param.default;
}

/** The clip with `value`: as a keyframe at `at` if the value moves, else for all of the clip. */
export function withValue(clip: Clip, name: string, at: number, value: ParamValue): Clip {
  return keyframesOf(clip, name).length ? withKeyframe(clip, name, at, value) : { ...clip, values: { ...clip.values, [name]: value } };
}

/** The clip follows its preset again with `name`. */
export function followingPreset(clip: Clip, name: string): Clip {
  const { [name]: _value, ...values } = clip.values ?? {};
  const { [name]: _keyframes, ...keyframes } = clip.keyframes ?? {};
  return { ...clip, values, keyframes };
}

/** The clip's values at `at` kept as preset `slot`, which it follows then. What the beat moves in the preset it followed, and
 *  the clip does not set itself, still moves. */
export function storingPreset(timeline: Timeline, id: number, { slot, params, at }: { slot: number; params: readonly Param[]; at: number }): Timeline {
  const found = findClip(timeline, id);
  if (!found) return timeline;
  const { clip, target } = found;
  const values = Object.fromEntries(params.filter((param) => param.kind !== "event").map((param) => [param.name, valueOf(timeline, clip, param, at)]));
  const followed = presetOf(timeline, clip);
  const animations = Object.fromEntries(Object.entries(followed?.animations ?? {}).filter(([name]) => !setsItself(clip, name)));
  const stored = withPreset(timeline, { scene: clip.scene, slot, preset: { ...followed, values, animations } });
  return withClip(stored, target, { ...clip, preset: slot, values: {} });
}

/** The next keyframe of the value after `time` (`by` 1) or the one before (-1), in the clip `id` or another one of its scene on its
 *  track. */
export function keyframeBeside(timeline: Timeline, id: number, name: string, { time, by }: { time: number; by: 1 | -1 }): { clip: number; time: number } | undefined {
  const found = findClip(timeline, id);
  if (!found) return undefined;
  const ofScene = clipsOn(timeline, found.target).filter((clip) => clip.scene === found.clip.scene);
  const moments = ofScene.flatMap((clip) => keyframesOf(clip, name).filter(({ at }) => isInside(clip, at)).map(({ at }) => ({ clip: clip.id, time: clip.start + at })));
  return moments.filter((moment) => (moment.time - time) * by > 0.03).sort((a, b) => (a.time - b.time) * by)[0];
}
