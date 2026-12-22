import { expect, test } from "vitest";
import type { Clip, Param, Timeline } from "../../../../generated/index.ts";
import { CAMERA_NAMES, cameraParams } from "../../../../core/camera/camera.ts";
import { valueOf } from "./clip-values.ts";
import { cameraKeyNear, cameraKeyTimes, withCameraKey, withoutCameraKey } from "./camera-keys.ts";

// (as a cables patch names a shader's uniforms: after their op)
const params: Param[] = [{ name: "shader/speed", label: "speed", kind: "float", min: 0, max: 2, default: 1 }, ...CAMERA_NAMES.map((name, k): Param => ({ name: `shader/${name}`, label: name, kind: "float", min: -20, max: 20, default: k }))];
const camera = cameraParams(params)!;
const timeline = { presets: {} } as unknown as Timeline;
const clip: Clip = { id: 1, start: 10, length: 8, scene: "g/a", fade: 0, fadeOut: 0, values: { "shader/camPosX": 5, "shader/speed": 2 } };

test("a camera key holds all eight values as they are there, on a smooth path", () => {
  const keyed = withCameraKey(timeline, clip, { at: 2, camera });
  expect(Object.keys(keyed.keyframes ?? {}).sort()).toEqual(CAMERA_NAMES.map((name) => `shader/${name}`).sort());
  expect(keyed.keyframes?.["shader/camPosX"]).toEqual([{ at: 2, value: 5, ease: "smooth" }]);
  expect(keyed.values, "the camera's own values are its keys now").toEqual({ "shader/speed": 2 });
  const moved = { ...keyed, keyframes: { ...keyed.keyframes, "shader/camPosX": [...(keyed.keyframes?.["shader/camPosX"] ?? []), { at: 6, value: 9, ease: "smooth" as const }] } };
  const twice = withCameraKey(timeline, moved, { at: 4, camera });
  expect(cameraKeyTimes(twice, camera)).toEqual([2, 4, 6]);
  expect(valueOf(timeline, twice, camera[0], 4)).toBeCloseTo(7, 9);
  expect(cameraKeyNear(twice, 4.02, 0.05, camera)).toBe(4);
  expect(cameraKeyTimes(withoutCameraKey(twice, 4, camera), camera)).toEqual([2, 6]);
});
