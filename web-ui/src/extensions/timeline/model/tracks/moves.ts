import type { Clip, Timeline, TrackTarget } from "../../../../generated/index.ts";
import { withClip, withTrack } from "./placing.ts";
import { endOf, ROUNDING } from "./room.ts";
import { clipsOn, findClip } from "./tracks.ts";
import { rippleDelete, shiftedFrom } from "./trims.ts";

/** Keyframe moments as equal as this (seconds) are the same: a split moves them by a sum. */
const SAME_MOMENT = 1e-6;

/** The clip `id` `places` clips later on its track (earlier: negative), from edit to edit as Resolve's MOVE: the track closes up
 *  where it was and makes room where it goes. */
export function moved(timeline: Timeline, id: number, places: number): Timeline {
  const found = findClip(timeline, id);
  if (!found || !places) return timeline;
  const { clip, target } = found;
  const clips = clipsOn(timeline, target);
  const from = clips.findIndex((each) => each.id === id);
  const to = Math.max(0, Math.min(clips.length - 1, from + places));
  if (to === from) return timeline;
  const without = rippleDelete(timeline, id);
  const rest = clipsOn(without, target);
  const at = to > from ? endOf(rest[to - 1]) : rest[to].start;
  const made = withTrack(without, target, (now) => shiftedFrom(now, at - ROUNDING, clip.length));
  return withClip(made, target, { ...withoutDissolve(clip), start: at });
}

/** The two parts of a split at `time` on `target` (within `near` seconds): touching, of the same scene and preset with the same
 *  values, the second going on where the first stops (as `split` leaves them). null: none there. */
export function splitAt(timeline: Timeline, target: TrackTarget, time: number, near: number): { first: Clip; second: Clip } | null {
  const clips = clipsOn(timeline, target);
  const k = clips.findIndex((clip, j) => j > 0 && Math.abs(clip.start - time) <= near && isSplit(clips[j - 1], clip));
  return k < 0 ? null : { first: clips[k - 1], second: clips[k] };
}

/** The two parts as one clip again. */
export function joined(timeline: Timeline, { first, second }: { first: Clip; second: Clip }): Timeline {
  const found = findClip(timeline, first.id);
  if (!found) return timeline;
  const one = { ...first, length: endOf(second) - first.start, fadeOut: second.fadeOut };
  return withTrack(timeline, found.target, (clips) => clips.filter((clip) => clip.id !== second.id).map((clip) => (clip.id === first.id ? one : clip)));
}

function isSplit(first: Clip, second: Clip): boolean {
  const same = (a: unknown, b: unknown) => JSON.stringify(a ?? {}) === JSON.stringify(b ?? {});
  const touches = Math.abs(endOf(first) - second.start) <= ROUNDING * 10;
  const isPlain = !second.dissolve && second.fade === 0 && first.fadeOut === 0;
  return touches && isPlain && first.scene === second.scene && first.preset === second.preset && same(first.values, second.values) && same(moments(first, first.length), moments(second, 0));
}

/** The clip's keyframes, their moments `by` seconds earlier and rounded. */
function moments(clip: Clip, by: number): unknown {
  const round = (at: number) => Math.round((at - by) / SAME_MOMENT) * SAME_MOMENT;
  return Object.fromEntries(Object.entries(clip.keyframes ?? {}).map(([name, list]) => [name, list.map((keyframe) => ({ ...keyframe, at: round(keyframe.at) }))]));
}

function withoutDissolve(clip: Clip): Clip {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}
