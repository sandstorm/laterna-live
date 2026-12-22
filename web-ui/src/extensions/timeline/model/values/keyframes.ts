import type { Clip, Ease, Keyframe, Param, ParamValue } from "../../../../generated/index.ts";
import { isCameraName } from "../../../../core/camera/camera.ts";

/** A keyframe this close to a moment (seconds) is the one there. */
const NEAR = 0.03;
/** Into how many straight pieces a soft way is drawn. */
const SOFT_PIECES = 16;

export function keyframesOf(clip: Clip, name: string): readonly Keyframe[] {
  return clip.keyframes?.[name] ?? [];
}

/** The keyframe at `at` seconds after the clip's start. */
export function keyframeAt(clip: Clip, name: string, at: number): Keyframe | undefined {
  return keyframesOf(clip, name).find((keyframe) => Math.abs(keyframe.at - at) < NEAR);
}

/** Whether the keyframe is seen: one outside of its clip (it was trimmed) only says where the value goes. */
export function isInside(clip: Clip, at: number): boolean {
  return at >= -0.01 && at <= clip.length + 0.01;
}

/** The value has nothing in between: it jumps from keyframe to keyframe. */
export function jumps(param: Param): boolean {
  return !["float", "color", "point"].includes(param.kind);
}

/** What `keyframes` (at least one) say `at` seconds after the clip's start, as the show does it (keyframes.rs). */
export function keyedValue(keyframes: readonly Keyframe[], at: number, onlyJumps = false): ParamValue {
  const next = keyframes.findIndex((keyframe) => keyframe.at > at);
  if (next === 0) return keyframes[0].value;
  const from = keyframes[next < 0 ? keyframes.length - 1 : next - 1];
  const to = keyframes[next];
  if (!to || onlyJumps) return from.value;
  if (from.ease === "smooth") return smooth(keyframes, keyframes.indexOf(from), at) ?? from.value;
  return between(from.value, to.value, progress(from.ease, (at - from.at) / (to.at - from.at)));
}

/** The value at `at` between keyframe `k` and the next on the curve through the ones around (keyframes.rs: `smooth`); null: the values
 *  are not numbers of one kind. */
function smooth(keyframes: readonly Keyframe[], k: number, at: number): ParamValue | null {
  const [t0, t1] = [keyframes[k].at, keyframes[k + 1].at];
  const h = t1 - t0;
  const x = (at - t0) / h;
  const [x2, x3] = [x * x, x * x * x];
  const weights = [0, 2 * x3 - 3 * x2 + 1, -2 * x3 + 3 * x2, 0];
  for (const [end, factor] of [[k, (x3 - 2 * x2 + x) * h], [k + 1, (x3 - x2) * h]]) {
    if (end > 0 && end + 1 < keyframes.length) {
      const span = keyframes[end + 1].at - keyframes[end - 1].at;
      weights[end + 2 - k] += factor / span;
      weights[end - k] -= factor / span;
    }
  }
  const terms = weights.flatMap((weight, i) => (weight !== 0 ? [{ value: keyframes[k + i - 1].value, weight }] : []));
  return weightedSum(terms);
}

/** `value * weight` added up, of numbers of one kind (null: they are not). */
function weightedSum(terms: readonly { value: ParamValue; weight: number }[]): ParamValue | null {
  const parts = terms.map(({ value }) => (typeof value === "number" ? [value] : Array.isArray(value) ? value.map(Number) : null));
  const size = parts[0]?.length;
  if (!size || parts.some((part) => part?.length !== size)) return null;
  const sum = Array.from({ length: size }, (_, c) => terms.reduce((total, { weight }, i) => total + (parts[i] as number[])[c] * weight, 0));
  return (typeof terms[0].value === "number" ? sum[0] : sum) as ParamValue;
}

/** A value at a moment, for drawing. */
export interface Waypoint {
  readonly at: number;
  readonly value: ParamValue;
}

/** The way of the value from 0 to `length`: straight from one of these to the next. (Two at one moment: it jumps.) */
export function waypoints(keyframes: readonly Keyframe[], length: number, onlyJumps = false): Waypoint[] {
  const inside = keyframes.flatMap((_, k) => piecesTo(keyframes, k, onlyJumps)).filter(({ at }) => at > 0 && at < length);
  return [{ at: 0, value: keyedValue(keyframes, 0, onlyJumps) }, ...inside, { at: length, value: keyedValue(keyframes, length, onlyJumps) }];
}

/** The clip with a keyframe for `value` at `at`; the one there gets it. A new one goes on smoothly: a camera's on a curve through its
 *  keyframes (a path), anything else slowly off and slowly there. */
export function withKeyframe(clip: Clip, name: string, at: number, value: ParamValue): Clip {
  const there = keyframeAt(clip, name, at);
  return withKeyframes(clip, name, [...others(clip, name, there), { at: there?.at ?? at, ease: there?.ease ?? (isCameraName(name) ? "smooth" : "soft"), value }]);
}

/** The clip without the keyframe at `at`; without its last one the value stays as it was. */
export function withoutKeyframe(clip: Clip, name: string, at: number): Clip {
  const there = keyframeAt(clip, name, at);
  if (!there) return clip;
  const left = others(clip, name, there);
  const next = withKeyframes(clip, name, left);
  return left.length ? next : { ...next, values: { ...next.values, [name]: there.value } };
}

/** The keyframe at `from` is at `at` now, with `value`; one that was there already is gone. */
export function movingKeyframe(clip: Clip, name: string, { from, at, value }: { from: number; at: number; value?: ParamValue }): Clip {
  const moved = keyframeAt(clip, name, from);
  if (!moved) return clip;
  const left = others(clip, name, moved).filter((keyframe) => Math.abs(keyframe.at - at) >= NEAR);
  return withKeyframes(clip, name, [...left, { ...moved, at, value: value ?? moved.value }]);
}

/** Another way from the keyframe at `at` to the next one. */
export function withEase(clip: Clip, name: string, at: number, ease: Ease): Clip {
  const there = keyframeAt(clip, name, at);
  return there ? withKeyframes(clip, name, [...others(clip, name, there), { ...there, ease }]) : clip;
}

function others(clip: Clip, name: string, keyframe: Keyframe | undefined): Keyframe[] {
  return keyframesOf(clip, name).filter((other) => other !== keyframe);
}

function withKeyframes(clip: Clip, name: string, keyframes: Keyframe[]): Clip {
  const { [name]: _old, ...rest } = clip.keyframes ?? {};
  return { ...clip, keyframes: keyframes.length ? { ...rest, [name]: keyframes.sort((a, b) => a.at - b.at) } : rest };
}

/** From the keyframe `k` until just before the next. */
function piecesTo(keyframes: readonly Keyframe[], k: number, onlyJumps: boolean): Waypoint[] {
  const [from, to] = [keyframes[k], keyframes[k + 1]];
  if (!to) return [from];
  if (onlyJumps || from.ease === "hold") return [from, { at: to.at, value: from.value }];
  const pieces = from.ease === "line" ? 1 : SOFT_PIECES;
  return Array.from({ length: pieces }, (_, piece) => {
    const at = from.at + (to.at - from.at) * (piece / pieces);
    return { at, value: keyedValue(keyframes, at) };
  });
}

/** How far the value is after the part `x` (0..1) of the time. */
function progress(ease: Ease, x: number): number {
  if (ease === "hold") return 0;
  return ease === "soft" ? x * x * (3 - 2 * x) : x;
}

/** The part `x` (0..1) of the way from `a` to `b`; what is no number stays at `a`. */
function between(a: ParamValue, b: ParamValue, x: number): ParamValue {
  if (typeof a === "number" && typeof b === "number") return a + (b - a) * x;
  if (Array.isArray(a) && Array.isArray(b) && a.length === b.length) return a.map((v, k) => v + (b[k] - v) * x) as ParamValue;
  return a;
}
