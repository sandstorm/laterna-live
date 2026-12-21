import type { Clip, Timeline, Track, TrackTarget } from "../../../../generated/index.ts";
import { allClips, endOf, findClip, ROUNDING, sameTarget } from "./tracks.ts";

/** What is left of a clip and shorter than this (seconds) goes with the rest. */
const NOTHING = 0.001;

/** The timeline with `clip` on `target`, new or in place of the one with its number. The clips there make room: they are
 *  trimmed, split, or gone. (The show only checks: what it is sent has to be finished.) */
export function withClip(timeline: Timeline, target: TrackTarget, clip: Clip): Timeline {
  const rest = withoutClip(timeline, clip.id);
  const taken = new Set([...allClips(timeline).map((other) => other.id), clip.id]);
  return withTrack(rest, target, (clips) => [...clips.flatMap((other) => besides(other, clip, taken)), clip]);
}

export function withoutClip(timeline: Timeline, id: number): Timeline {
  return { ...timeline, tracks: timeline.tracks.map((track) => ({ ...track, clips: track.clips.filter((clip) => clip.id !== id) })) };
}

/** The timeline with other clips on `target` (brought in order here), which may not have been there. */
export function withTrack(timeline: Timeline, target: TrackTarget, change: (clips: Clip[]) => Clip[]): Timeline {
  const isThere = timeline.tracks.some((track) => sameTarget(track.target, target));
  const tracks = isThere ? timeline.tracks : [...timeline.tracks, { target, clips: [] }];
  const changed = (track: Track) => ({ ...track, clips: change(track.clips).sort((a, b) => a.start - b.start) });
  return { ...timeline, tracks: tracks.map((track) => (sameTarget(track.target, target) ? changed(track) : track)) };
}

/** The clip `id` in two at `time` (outside of it: nothing happens). */
export function split(timeline: Timeline, id: number, time: number): Timeline {
  const found = findClip(timeline, id);
  if (!found || time <= found.clip.start + NOTHING || time >= endOf(found.clip) - NOTHING) return timeline;
  const second = { ...startingAt(found.clip, time), id: freshId(timeline, id) };
  return withClip(timeline, found.target, second);
}

/** The clip from `start` on, its end where it was; its keyframes stay where they are in the timeline. */
export function startingAt(clip: Clip, start: number): Clip {
  const by = start - clip.start;
  const moved = Object.entries(clip.keyframes ?? {}).map(([name, keyframes]) => [name, keyframes.map((keyframe) => ({ ...keyframe, at: keyframe.at - by }))]);
  return { ...clip, start, length: clip.length - by, fade: by > 0 ? 0 : clip.fade, keyframes: Object.fromEntries(moved) };
}

/** The clip until `end`, its start where it was. */
export function endingAt(clip: Clip, end: number): Clip {
  const length = end - clip.start;
  return { ...clip, length, fade: Math.min(clip.fade, length) };
}

/** A number for a new clip that no other one has; `like`: always the same one for the same clip and timeline (a clip split
 *  again and again while another is dragged over it must not become a new one each time: the show would load it again). */
export function freshId(timeline: Timeline, like?: number): number {
  return freeId(new Set(allClips(timeline).map((clip) => clip.id)), like);
}

function freeId(taken: ReadonlySet<number>, like?: number): number {
  let id = like === undefined ? Math.floor(Math.random() * 0xffffffff) : (Math.imul(like, 2654435761) + 1) >>> 0;
  while (taken.has(id)) id = (id + 1) >>> 0;
  return id;
}

/** What is left of `clip` when `placed` is put on its track: all, one end, both (the second is a clip of its own), or nothing.
 *  `taken`: the numbers in use, those given here too. */
function besides(clip: Clip, placed: Clip, taken: Set<number>): Clip[] {
  if (endOf(clip) <= placed.start + ROUNDING || clip.start >= endOf(placed) - ROUNDING) return [clip];
  const before = placed.start - clip.start > NOTHING ? [endingAt(clip, placed.start)] : [];
  if (endOf(clip) - endOf(placed) <= NOTHING) return before;
  const after = startingAt(clip, endOf(placed));
  if (!before.length) return [after];
  const id = freeId(taken, clip.id);
  taken.add(id);
  return [...before, { ...after, id }];
}
