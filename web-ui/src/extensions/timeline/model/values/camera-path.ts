import type { Clip, Param, Timeline } from "../../../../generated/index.ts";
import { add, cameraOf, project, scale, sub, viewOf, type Camera, type Vec3, type View } from "../../../../core/camera/camera.ts";
import { valueOf } from "./clip-values.ts";
import { withKeyframe } from "./keyframes.ts";
import { cameraKeyTimes } from "./camera-keys.ts";

/** A camera key of a clip: when (seconds after its start) and the camera there. */
export interface CameraKey {
  readonly at: number;
  readonly camera: Camera;
}

// `camera`: the scene's eight camera controls, in order (core/camera `cameraParams`).

/** Which of a key's points a drag moves. */
export type KeyPart = "pos" | "target";

/** The camera of `clip` at `at` (seconds after its start), as the clip sets it. */
export function cameraAt(timeline: Timeline, clip: Clip, camera: readonly Param[], at: number): Camera {
  const values = camera.map((param) => valueOf(timeline, clip, param, at));
  return cameraOf((_, k) => (typeof values[k] === "number" ? values[k] : 0));
}

/** The clip's camera keys, in order. */
export function cameraKeysOf(timeline: Timeline, clip: Clip, camera: readonly Param[]): CameraKey[] {
  return cameraKeyTimes(clip, camera).map((at) => ({ at, camera: cameraAt(timeline, clip, camera, at) }));
}

/** The clip with the position (or the target) of its camera key at `at` moved by `by`. */
export function withKeyMoved(timeline: Timeline, clip: Clip, { at, camera, part, by }: { at: number; camera: readonly Param[]; part: KeyPart; by: Vec3 }): Clip {
  const to = add(cameraAt(timeline, clip, camera, at)[part], by);
  const moved = part === "pos" ? camera.slice(0, 3) : camera.slice(3, 6);
  return moved.reduce((next, { name }, k) => withKeyframe(next, name, at, to[k]), clip);
}

/** The key whose position is nearest `uv` in the picture of `view` (see \`project\`), within `reach`; null: none is. */
export function keyNear(view: View, keys: readonly CameraKey[], uv: readonly [number, number], reach: number): CameraKey | null {
  let best: { key: CameraKey; distance: number } | null = null;
  for (const key of keys) {
    const seen = project(view, key.camera.pos);
    const distance = seen ? Math.hypot(seen.uv[0] - uv[0], seen.uv[1] - uv[1]) : Infinity;
    if (distance <= reach && (!best || distance < best.distance)) best = { key, distance };
  }
  return best?.key ?? null;
}

/** A move of `point` in the picture's plane that keeps it under the pointer: `dx`, `dy` in parts of the picture's height. */
export function inPicturePlane(view: View, point: Vec3, dx: number, dy: number): Vec3 {
  const depth = project(view, point)?.depth ?? 1;
  const height = 2 * view.tan * depth;
  return add(scale(view.right, dx * height), scale(view.up, dy * height));
}

/** The eye turned to see all of `points` (and the origin, where the subject is), looking the way `from` does. */
export function framing(points: readonly Vec3[], from: Camera): Camera {
  const all: Vec3[] = [[0, 0, 0], ...points];
  const low = [0, 1, 2].map((k) => Math.min(...all.map((p) => p[k])));
  const high = [0, 1, 2].map((k) => Math.max(...all.map((p) => p[k])));
  const centre: Vec3 = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2];
  // (the subject is about 2 units tall: at least that fits)
  const radius = Math.max(1.2, ...all.map((p) => Math.hypot(...sub(p, centre))));
  const distance = (radius / Math.sin((from.fov * Math.PI) / 360)) * 1.1;
  const fwd = viewOf(from).fwd;
  return { ...from, pos: sub(centre, scale(fwd, distance)), target: centre };
}
