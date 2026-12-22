import { expect, test } from "vitest";
import type { Param } from "../../generated/index.ts";
import { CAMERA_NAMES, cameraNamesOf, cameraParams, isCameraName } from "./camera.ts";

const named = (prefix: string, count = 8) => CAMERA_NAMES.slice(0, count).map((name) => (prefix ? `${prefix}/${name}` : name));

test("a shader's uniforms are named after their op; patch variables are bare", () => {
  // (16y Wireframe N as it loads)
  expect(cameraNamesOf(["threshold", "shader/speed", "shader/wander", ...named("shader")])).toEqual(named("shader"));
  expect(cameraNamesOf(["speed", ...named("")])).toEqual(named(""));
  expect(cameraNamesOf(named("shader", 7))).toBeNull();
  expect(isCameraName("shader/camFov") && !isCameraName("shader/speed")).toBe(true);
});

test("of two shaders with a camera, the first whole one", () => {
  expect(cameraNamesOf([...named("a", 7), ...named("b"), ...named("c")])).toEqual(named("b"));
  const params = named("c").map((name): Param => ({ name, label: name, kind: "float", min: 0, max: 1, default: 0 }));
  expect(cameraParams(params)?.map((param) => param.name)).toEqual(named("c"));
});
