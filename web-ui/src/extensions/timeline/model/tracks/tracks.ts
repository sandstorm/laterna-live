import type { Clip, Keyframes, Me, Timeline, TrackTarget } from "../../../../generated/index.ts";

/** Clips that overlap by no more than this (seconds) do not: moments are sums, and those are rounded (the show allows a little
 *  more, track.rs). */
export const ROUNDING = 1e-7;

export function sameTarget(a: TrackTarget, b: TrackTarget): boolean {
  return a.me === b.me && (a.dsk ?? null) === (b.dsk ?? null);
}

/** What the page calls it. */
export function targetName(target: TrackTarget): string {
  return target.dsk === undefined ? target.me : `${target.me} DSK ${target.dsk + 1}`;
}

/** The tracks there are: for each ME its keys, then its background; then what the timeline has for MEs the show lacks. */
export function trackTargets(mes: readonly Me[], timeline: Timeline | null): TrackTarget[] {
  const known = mes.flatMap((me): TrackTarget[] => [...me.dsks.map((_, dsk) => ({ me: me.name, dsk })), { me: me.name }]);
  const others = (timeline?.tracks ?? []).filter((track) => track.clips.length && !known.some((target) => sameTarget(target, track.target)));
  return [...known, ...others.map((track) => track.target)];
}

export function endOf(clip: Clip): number {
  return clip.start + clip.length;
}

export function clipsOn(timeline: Timeline, target: TrackTarget): Clip[] {
  return timeline.tracks.find((track) => sameTarget(track.target, target))?.clips ?? [];
}

export function allClips(timeline: Timeline): Clip[] {
  return timeline.tracks.flatMap((track) => track.clips);
}

/** The clip `id` and its track (null: gone, someone else removed it). */
export function findClip(timeline: Timeline, id: number | null): { clip: Clip; target: TrackTarget } | null {
  for (const { target, clips } of timeline.tracks) {
    const clip = clips.find((other) => other.id === id);
    if (clip) return { clip, target };
  }
  return null;
}

/** The clip on `target` at `time`. */
export function clipAt(timeline: Timeline, target: TrackTarget, time: number): Clip | undefined {
  return clipsOn(timeline, target).find((clip) => time >= clip.start - ROUNDING && time < endOf(clip) - ROUNDING);
}

/** Where the last clip or song ends. */
export function endOfAll(timeline: Timeline): number {
  return Math.max(0, ...allClips(timeline).map(endOf), ...timeline.songs.map((song) => song.start + song.length));
}

/** Whether the show would take the timeline: each clip right in itself, none reaching into the next one (clip.rs, track.rs). */
export function isRight(timeline: Timeline): boolean {
  const follows = (clip: Clip, before: Clip | undefined) => !before || endOf(before) - clip.start <= ROUNDING;
  return timeline.tracks.every(({ clips }) => clips.every((clip, k) => isRightClip(clip) && follows(clip, clips[k - 1])));
}

function isRightClip(clip: Clip): boolean {
  const inOrder = (keyframes: Keyframes) => keyframes.every((keyframe, k) => k === 0 || keyframes[k - 1].at < keyframe.at);
  return clip.start >= 0 && clip.length > 0 && clip.fade >= 0 && clip.fade <= clip.length && Object.values(clip.keyframes ?? {}).every(inOrder);
}
