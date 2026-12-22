import { expect, test } from "vitest";
import type { Clip, Param, Timeline } from "../../../../generated/index.ts";
import { CAMERA_NAMES } from "../../../../core/camera/camera.ts";
import { valueOf } from "./clip-values.ts";
import { cameraKeyNear, cameraKeyTimes, withCameraKey, withoutCameraKey } from "./camera-keys.ts";

const params: Param[] = CAMERA_NAMES.map((name, k) => ({ name, label: name, kind: "float", min: -20, max: 20, default: k }));
const timeline = { presets: {} } as unknown as Timeline;
const clip: Clip = { id: 1, start: 10, length: 8, scene: "g/a", fade: 0, fadeOut: 0, values: { camPosX: 5, speed: 2 } };

test("a camera key holds all eight values as they are there, on a smooth path", () => {
  const keyed = withCameraKey(timeline, clip, { at: 2, params });
  expect(Object.keys(keyed.keyframes ?? {}).sort()).toEqual([...CAMERA_NAMES].sort());
  expect(keyed.keyframes?.camPosX).toEqual([{ at: 2, value: 5, ease: "smooth" }]);
  expect(keyed.values, "the camera's own values are its keys now").toEqual({ speed: 2 });
  const moved = { ...keyed, keyframes: { ...keyed.keyframes, camPosX: [...(keyed.keyframes?.camPosX ?? []), { at: 6, value: 9, ease: "smooth" as const }] } };
  const twice = withCameraKey(timeline, moved, { at: 4, params });
  expect(cameraKeyTimes(twice)).toEqual([2, 4, 6]);
  expect(valueOf(timeline, twice, params[0], 4)).toBeCloseTo(7, 9);
  expect(cameraKeyNear(twice, 4.02, 0.05)).toBe(4);
  expect(cameraKeyTimes(withoutCameraKey(twice, 4))).toEqual([2, 6]);
});
