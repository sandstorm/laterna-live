import { expect, test } from "vitest";
import { cameraOf, cameraValues, distanceOf, dolly, dragged, look, move, orbit, pan, project, twoFingered, viewOf, wheeled, type Camera, type Vec3 } from "./camera.ts";

const camera: Camera = { pos: [0, 2.1, 2.5], target: [0, -0.1, 0], roll: 0, fov: 43.6 };
const near = (a: Vec3, b: Vec3) => a.forEach((v, k) => expect(v).toBeCloseTo(b[k], 9));

test("the eight values, by name and back", () => {
  const values = new Map(cameraValues(camera));
  expect(cameraOf((name) => values.get(name) ?? NaN)).toEqual(camera);
});

test("orbit keeps the target and the distance; the target stays in the middle", () => {
  const turned = orbit(camera, 0.7, 0.2);
  near(turned.target, camera.target);
  expect(distanceOf(turned)).toBeCloseTo(distanceOf(camera), 9);
  expect(turned.pos[0]).not.toBeCloseTo(0, 3);
  const { uv } = project(viewOf(turned), turned.target) ?? { uv: [1, 1] };
  expect(Math.hypot(...uv)).toBeCloseTo(0, 9);
  expect(orbit(camera, 0, 9).pos[1], "never over the top").toBeLessThan(camera.target[1] + distanceOf(camera));
});

test("dolly, pan, look and move", () => {
  expect(distanceOf(dolly(camera, 0.5))).toBeCloseTo(distanceOf(camera) / 2, 9);
  const panned = pan(camera, 0.1, 0);
  expect(distanceOf(panned)).toBeCloseTo(distanceOf(camera), 9);
  expect(panned.pos[0]).toBeLessThan(0);
  const looked = look(camera, 0.3, 0);
  near(looked.pos, camera.pos);
  expect(distanceOf(looked)).toBeCloseTo(distanceOf(camera), 9);
  const ahead = move(camera, { forward: 1, right: 0, up: 0 });
  expect(distanceOf(ahead)).toBeCloseTo(distanceOf(camera), 9);
  expect(ahead.pos[2]).toBeLessThan(camera.pos[2]);
});

test("roll turns the picture: the right side goes up", () => {
  const view = viewOf({ pos: [0, 0, 6], target: [0, 0, 0], roll: 90, fov: 40 });
  near(view.right, [0, 1, 0]);
});

test("a hand's moves: orbit keeps the target, fly the position", () => {
  const orbited = dragged(camera, "orbit", { dx: 0.2, dy: 0.1, shift: false });
  near(orbited.target, camera.target);
  const looked = dragged(camera, "fly", { dx: 0.2, dy: 0, shift: false });
  near(looked.pos, camera.pos);
  expect(distanceOf(twoFingered(camera, "orbit", { dx: 0, dy: 0, spread: 2 }))).toBeCloseTo(distanceOf(camera) / 2, 9);
  expect(wheeled(camera, "fly", -1).pos[2]).toBeLessThan(camera.pos[2]);
  expect(distanceOf(wheeled(camera, "orbit", 1))).toBeGreaterThan(distanceOf(camera));
});
