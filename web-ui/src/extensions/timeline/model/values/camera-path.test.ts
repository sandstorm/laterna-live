import { expect, test } from "vitest";
import type { Clip, Param, Timeline } from "../../../../generated/index.ts";
import { CAMERA_NAMES, project, viewOf, type Camera } from "../../../../core/camera/camera.ts";
import { cameraKeysOf, framing, inPicturePlane, keyNear, withKeyMoved } from "./camera-path.ts";

const PARAMS: Param[] = CAMERA_NAMES.map((name) => ({ name, label: name, kind: { type: "float", min: -20, max: 20 }, default: name === "camFov" ? 40 : 0 }) as unknown as Param);
const TIMELINE = { tracks: [], songs: [], presets: {} } as unknown as Timeline;
const at = (time: number, pos: number[]) => Object.fromEntries(CAMERA_NAMES.map((name, k) => [name, [{ at: time, value: k < 3 ? pos[k] : name === "camFov" ? 40 : 0, ease: "smooth" }]]));
const twoKeys = (): Clip => {
  const [a, b] = [at(1, [0, 1, 5]), at(3, [4, 1, 0])];
  const keyframes = Object.fromEntries(CAMERA_NAMES.map((name) => [name, [...a[name], ...b[name]]]));
  return { id: 1, start: 10, length: 4, scene: "g/s", fade: 0, fadeOut: 0, keyframes } as unknown as Clip;
};

test("a clip's camera keys, and one moved", () => {
  const clip = twoKeys();
  expect(cameraKeysOf(TIMELINE, clip, PARAMS).map(({ at, camera }) => [at, camera.pos])).toEqual([[1, [0, 1, 5]], [3, [4, 1, 0]]]);
  const moved = withKeyMoved(TIMELINE, clip, { at: 3, params: PARAMS, part: "target", by: [0, 2, 0] });
  expect(cameraKeysOf(TIMELINE, moved, PARAMS)[1].camera.target).toEqual([0, 2, 0]);
  expect(cameraKeysOf(TIMELINE, moved, PARAMS)[0].camera).toEqual(cameraKeysOf(TIMELINE, clip, PARAMS)[0].camera);
});

test("picked where it is seen, moved under the pointer, all in the frame", () => {
  const eye: Camera = { pos: [0, 0, 10], target: [0, 0, 0], roll: 0, fov: 40 };
  const view = viewOf(eye);
  const keys = cameraKeysOf(TIMELINE, twoKeys(), PARAMS);
  const seen = project(view, keys[1].camera.pos)!.uv;
  expect(keyNear(view, keys, [seen[0] + 0.01, seen[1]], 0.05)?.at).toBe(3);
  expect(keyNear(view, keys, [-1, -1], 0.05)).toBeNull();
  // a fifth of the height to the right, at the target's depth (10): 2 * tan(20°) * 10 / 5
  expect(inPicturePlane(view, [0, 0, 0], 0.2, 0)[0]).toBeCloseTo(2 * Math.tan(Math.PI / 9) * 2);
  const framed = viewOf(framing(keys.map((key) => key.camera.pos), eye));
  for (const key of keys) {
    const [x, y] = project(framed, key.camera.pos)!.uv;
    expect(Math.abs(x) < 1 && Math.abs(y) < 1).toBe(true);
  }
});
