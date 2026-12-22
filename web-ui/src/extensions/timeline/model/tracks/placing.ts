import type { Clip, Timeline, Track, TrackTarget } from "../../../../generated/index.ts";
import { endOf, freeId, makingRoom, NOTHING, type Cut } from "./room.ts";
import { allClips, findClip, sameTarget } from "./tracks.ts";

/** The timeline with `clip` on `target`, new or in place of the one with its number. The clips there make room: they are
 *  trimmed, split, or gone. (The show only checks: what it is sent has to be finished.) */
export function withClip(timeline: Timeline, target: TrackTarget, clip: Clip): Timeline {
  const rest = withoutClip(timeline, clip.id);
  const taken = new Set([...allClips(timeline).map((other) => other.id), clip.id]);
  return withTrack(rest, target, (clips) => makingRoom(clips, clip, CUT, taken));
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

/** The clip from `start` on, its end and how it goes out where they were; its keyframes stay where they are in the timeline. A
 *  later start has no fade and no dissolve: the edit is somewhere else. */
export function startingAt(clip: Clip, start: number): Clip {
  const by = start - clip.start;
  if (by > 0 && clip.dissolve !== undefined) return startingAt(withoutDissolve(clip), start);
  const moved = Object.entries(clip.keyframes ?? {}).map(([name, keyframes]) => [name, keyframes.map((keyframe) => ({ ...keyframe, at: keyframe.at - by }))]);
  const length = clip.length - by;
  return { ...clip, start, length, fade: by > 0 ? 0 : clip.fade, fadeOut: Math.min(clip.fadeOut, length), keyframes: Object.fromEntries(moved) };
}

/** The clip until `end`, its start where it was; it goes out before the new end. */
export function endingAt(clip: Clip, end: number): Clip {
  const length = end - clip.start;
  const fade = Math.min(clip.fade, length);
  return { ...clip, length, fade, fadeOut: Math.min(clip.fadeOut, length - fade) };
}

function withoutDissolve(clip: Clip): Clip {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}

/** (Where another clip cuts it off there is no way out any more: that one comes in.) */
const CUT: Cut<Clip> = { startingAt, endingAt: (clip, end) => ({ ...endingAt(clip, end), fadeOut: 0 }) };

/** A number for a new clip that no other one has; `like`: always the same one for the same clip and timeline (a clip split
 *  again and again while another is dragged over it must not become a new one each time: the show would load it again). */
export function freshId(timeline: Timeline, like?: number): number {
  return freeId(new Set(allClips(timeline).map((clip) => clip.id)), like);
}
