// The laterna camera v1 (laterna-algo-camera in Rust): a 3D scene's camera as eight values, and the ways a person moves it.
// Orbit and free fly are only two ways of moving the position and the target; a camera is always the eight values.
import type { Param } from "../../generated/index.ts";

/** The eight controls, in this order (a scene's own names may have its op's before them: `shader/camPosX`, see `cameraParams`). */
export const CAMERA_NAMES = ["camPosX", "camPosY", "camPosZ", "camTargetX", "camTargetY", "camTargetZ", "camRoll", "camFov"] as const;

export type Vec3 = readonly [number, number, number];

/** A camera: where it is, the point it looks at, its roll and vertical field of view (degrees). */
export interface Camera {
  readonly pos: Vec3;
  readonly target: Vec3;
  readonly roll: number;
  readonly fov: number;
}

/** Its frame, as the shader works it out: axes and tan(fov / 2). */
export interface View {
  readonly pos: Vec3;
  readonly fwd: Vec3;
  readonly right: Vec3;
  readonly up: Vec3;
  readonly tan: number;
}

/** The closest the camera comes to its target (units). */
const NEAREST = 0.05;
/** It never looks quite straight up or down while orbiting (radians from the vertical). */
const POLE = 0.02;

/** Whether a control is one of a camera's eight: its name after the last "/" (a cables shader's uniforms are named after their op). */
export function isCameraName(name: string): boolean {
  return (CAMERA_NAMES as readonly string[]).includes(lastPart(name));
}

/** A scene's names of the eight values, in the order of CAMERA_NAMES (null: it has no camera). With several (two shaders that each
 *  have one), the first whole set in their order (as laterna-algo-camera's `CameraNames::of`). */
export function cameraNamesOf(names: readonly string[]): readonly string[] | null {
  const prefixes = [...new Set(names.filter(isCameraName).map((name) => name.slice(0, Math.max(0, name.lastIndexOf("/")))))];
  for (const prefix of prefixes) {
    const set = CAMERA_NAMES.map((name) => (prefix ? `${prefix}/${name}` : name));
    if (set.every((name) => names.includes(name))) return set;
  }
  return null;
}

/** A scene's camera controls: its eight, in the order of CAMERA_NAMES, all numbers (null: it has no camera). */
export function cameraParams(params: readonly Param[]): readonly Param[] | null {
  const names = cameraNamesOf(params.map((param) => param.name));
  const found = names?.map((name) => params.find((param) => param.name === name && param.kind === "float"));
  return found?.every(Boolean) ? (found as Param[]) : null;
}

function lastPart(name: string): string {
  return name.slice(name.lastIndexOf("/") + 1);
}

/** From the values by name (of CAMERA_NAMES) or by their place `k` in it. */
export function cameraOf(valueOf: (name: string, k: number) => number): Camera {
  const v = CAMERA_NAMES.map((name, k) => valueOf(name, k));
  return { pos: [v[0], v[1], v[2]], target: [v[3], v[4], v[5]], roll: v[6], fov: v[7] };
}

/** The eight values by name. */
export function cameraValues(camera: Camera): [string, number][] {
  const v = [...camera.pos, ...camera.target, camera.roll, camera.fov];
  return CAMERA_NAMES.map((name, k) => [name, v[k]]);
}

export function viewOf(camera: Camera): View {
  const fwd = normalize(sub(camera.target, camera.pos)) ?? [0, 0, -1];
  const worldUp: Vec3 = Math.abs(fwd[1]) > 0.999 ? [0, 0, -Math.sign(fwd[1])] : [0, 1, 0];
  const r0 = normalize(cross(fwd, worldUp)) ?? [1, 0, 0];
  const u0 = cross(r0, fwd);
  const roll = (camera.roll * Math.PI) / 180;
  const [sin, cos] = [Math.sin(roll), Math.cos(roll)];
  return { pos: camera.pos, fwd, right: add(scale(r0, cos), scale(u0, sin)), up: sub(scale(u0, cos), scale(r0, sin)), tan: Math.tan((camera.fov * Math.PI) / 360) };
}

/** Where `point` is in the picture: uv (-1..1 from bottom to top, x as far per unit) and depth; null: behind the camera. */
export function project(view: View, point: Vec3): { uv: [number, number]; depth: number } | null {
  const v = sub(point, view.pos);
  const z = dot(v, view.fwd);
  return z > 1e-6 ? { uv: [dot(v, view.right) / (z * view.tan), dot(v, view.up) / (z * view.tan)], depth: z } : null;
}

/** Turned round its target: `yaw` round the vertical, `pitch` up (radians); it never passes over the top. */
export function orbit(camera: Camera, yaw: number, pitch: number): Camera {
  const offset = sub(camera.pos, camera.target);
  const distance = Math.hypot(...offset);
  const azimuth = Math.atan2(offset[0], offset[2]) - yaw;
  const elevation = clamp(Math.asin(clamp(offset[1] / (distance || 1), -1, 1)) + pitch, -Math.PI / 2 + POLE, Math.PI / 2 - POLE);
  const pos = add(camera.target, [distance * Math.cos(elevation) * Math.sin(azimuth), distance * Math.sin(elevation), distance * Math.cos(elevation) * Math.cos(azimuth)]);
  return { ...camera, pos };
}

/** Nearer its target (`factor` < 1) or further. */
export function dolly(camera: Camera, factor: number): Camera {
  const offset = sub(camera.pos, camera.target);
  const distance = Math.max(Math.hypot(...offset) * factor, NEAREST);
  return { ...camera, pos: add(camera.target, scale(normalize(offset) ?? [0, 0, 1], distance)) };
}

/** Both moved in the picture's plane: `right`, `up` in parts of the picture's height at the target's distance. */
export function pan(camera: Camera, right: number, up: number): Camera {
  const view = viewOf(camera);
  const height = 2 * view.tan * Math.hypot(...sub(camera.target, camera.pos));
  const by = add(scale(view.right, -right * height), scale(view.up, -up * height));
  return { ...camera, pos: add(camera.pos, by), target: add(camera.target, by) };
}

/** Free fly: the direction turned (`yaw` right, `pitch` up, radians) from where it is; the target stays in front, as far. */
export function look(camera: Camera, yaw: number, pitch: number): Camera {
  const offset = sub(camera.target, camera.pos);
  const distance = Math.hypot(...offset) || 1;
  const azimuth = Math.atan2(offset[0], -offset[2]) + yaw;
  const elevation = clamp(Math.asin(clamp(offset[1] / distance, -1, 1)) + pitch, -Math.PI / 2 + POLE, Math.PI / 2 - POLE);
  const direction: Vec3 = [Math.cos(elevation) * Math.sin(azimuth), Math.sin(elevation), -Math.cos(elevation) * Math.cos(azimuth)];
  return { ...camera, target: add(camera.pos, scale(direction, distance)) };
}

/** Free fly: both moved along the view (`forward`), to the right and up (units). */
export function move(camera: Camera, { forward, right, up }: { forward: number; right: number; up: number }): Camera {
  const view = viewOf(camera);
  const by = add(add(scale(view.fwd, forward), scale(view.right, right)), scale(view.up, up));
  return { ...camera, pos: add(camera.pos, by), target: add(camera.target, by) };
}

/** How far it is from its target. */
export function distanceOf(camera: Camera): number {
  return Math.hypot(...sub(camera.target, camera.pos));
}

/** How a hand moves the camera: round its target, or flying (the target stays in front). */
export type Steering = "orbit" | "fly";

/** How far a drag over the whole height turns it (radians). */
const TURN = Math.PI;
/** A wheel step brings it this much nearer (orbit: a factor of the distance; fly: a part of the distance forward). */
const WHEEL_STEP = 0.12;

/** One finger or the mouse moved by `dx`, `dy` (parts of the surface's height, up positive): orbit turns round the target (Shift:
 *  pans), fly looks round. */
export function dragged(camera: Camera, steering: Steering, { dx, dy, shift }: { dx: number; dy: number; shift: boolean }): Camera {
  if (steering === "fly") return shift ? move(camera, sideways(camera, dx, dy)) : look(camera, dx * TURN * 0.5, dy * TURN * 0.5);
  return shift ? pan(camera, dx, dy) : orbit(camera, dx * TURN, -dy * TURN * 0.5);
}

/** Two fingers: orbit pans and pinches nearer; fly moves sideways and forward. */
export function twoFingered(camera: Camera, steering: Steering, { dx, dy, spread }: { dx: number; dy: number; spread: number }): Camera {
  if (steering === "fly") return move(camera, { ...sideways(camera, dx, dy), forward: (spread - 1) * Math.max(distanceOf(camera), 1) * 2 });
  return dolly(pan(camera, dx, dy), 1 / Math.max(spread, 0.01));
}

/** The wheel: `steps` back (positive) or forward. */
export function wheeled(camera: Camera, steering: Steering, steps: number): Camera {
  if (steering === "fly") return move(camera, { forward: -steps * WHEEL_STEP * Math.max(distanceOf(camera), 1), right: 0, up: 0 });
  return dolly(camera, Math.exp(steps * WHEEL_STEP));
}

/** A move sideways that keeps the picture under the fingers (as `pan`). */
function sideways(camera: Camera, dx: number, dy: number): { forward: number; right: number; up: number } {
  const height = 2 * viewOf(camera).tan * Math.max(distanceOf(camera), 1);
  return { forward: 0, right: -dx * height, up: -dy * height };
}

export function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function sub(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

export function scale(a: Vec3, s: number): Vec3 {
  return [a[0] * s, a[1] * s, a[2] * s];
}

export function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize(a: Vec3): Vec3 | null {
  const length = Math.hypot(...a);
  return length > 1e-12 ? scale(a, 1 / length) : null;
}

function clamp(x: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, x));
}
