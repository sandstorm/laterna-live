import type { Clip, Param, Timeline } from "../../../../generated/index.ts";
import { CAMERA_NAMES } from "../../../../core/camera/camera.ts";
import { valueOf } from "./clip-values.ts";
import { isInside, keyframesOf, withKeyframe, withoutKeyframe } from "./keyframes.ts";

/** Keyframes of the camera's values this close (seconds) are one camera key. */
const NEAR = 0.03;

/** The moments (seconds after the clip's start) where the clip has keyframes of its camera, inside it, in order. */
export function cameraKeyTimes(clip: Clip): number[] {
  const all = CAMERA_NAMES.flatMap((name) => keyframesOf(clip, name).map(({ at }) => at)).filter((at) => isInside(clip, at)).sort((a, b) => a - b);
  return all.filter((at, k) => k === 0 || at - all[k - 1] >= NEAR);
}

/** The clip with a key of all eight camera values at `at` (seconds after its start), as they are there now: they follow a smooth path
 *  through its keys from then on. `params`: the scene's controls (the eight among them). */
export function withCameraKey(timeline: Timeline, clip: Clip, { at, params }: { at: number; params: readonly Param[] }): Clip {
  const camera = params.filter((param) => (CAMERA_NAMES as readonly string[]).includes(param.name));
  const keyed = camera.reduce((next, param) => withKeyframe(next, param.name, at, valueOf(timeline, clip, param, at)), clip);
  // (the clip's own values of the camera say nothing any more: its keys do)
  const values = Object.fromEntries(Object.entries(keyed.values ?? {}).filter(([name]) => !camera.some((param) => param.name === name)));
  return { ...keyed, values };
}

/** The clip without its camera key at `at`. */
export function withoutCameraKey(clip: Clip, at: number): Clip {
  return CAMERA_NAMES.reduce((next, name) => withoutKeyframe(next, name, at), clip);
}

/** The camera key nearest `at` within `near` seconds (null: none). */
export function cameraKeyNear(clip: Clip, at: number, near: number): number | null {
  const nearest = cameraKeyTimes(clip).reduce<number | null>((best, time) => (Math.abs(time - at) <= near && (best === null || Math.abs(time - at) < Math.abs(best - at)) ? time : best), null);
  return nearest;
}
