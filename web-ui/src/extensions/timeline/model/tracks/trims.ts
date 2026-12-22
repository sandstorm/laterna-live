import type { Clip, Timeline, TrackTarget } from "../../../../generated/index.ts";
import { endingAt, startingAt, withTrack, withoutClip } from "./placing.ts";
import { endOf, ROUNDING } from "./room.ts";
import { clipsOn, findClip } from "./tracks.ts";

/** The shortest a clip gets by trimming (seconds). */
export const SHORTEST = 0.2;

/** An edit of the clip `id` by `by` seconds (later: positive), as the Speed Editor's wheel makes it. Each keeps the clips of its
 *  track apart; the other tracks and the songs stay where they are. */
export type Trim = (timeline: Timeline, id: number, by: number) => Timeline;

/** Its start moves, as if its scene began later (keyframes with it); the clip stays where it starts and the clips after it on the
 *  track follow its end (a ripple trim of its head). */
export const trimStart: Trim = (timeline, id, by) =>
  rippled(timeline, id, (clip) => {
    const cut = Math.min(by, clip.length - SHORTEST);
    return { ...startingAt(clip, clip.start + cut), start: clip.start };
  });

/** Its end moves; the clips after it on the track follow (a ripple trim of its tail). */
export const trimEnd: Trim = (timeline, id, by) => rippled(timeline, id, (clip) => endingAt(clip, Math.max(clip.start + SHORTEST, endOf(clip) + by)));

/** The cut between the clip and the one right after it moves: one ends, the other starts there (a roll). Without one right after,
 *  its end moves up to the next clip. */
export const roll: Trim = (timeline, id, by) =>
  onTrack(timeline, id, (clips, k) => {
    const [clip, next] = [clips[k], clips[k + 1]];
    const touches = !!next && next.start - endOf(clip) <= ROUNDING;
    const latest = next ? (touches ? endOf(next) - SHORTEST : next.start) : Infinity;
    const end = Math.min(latest, Math.max(clip.start + SHORTEST, endOf(clip) + by));
    const rolled = touches ? [endingAt(clip, end), startingAt(next, end)] : [endingAt(clip, end), ...(next ? [next] : [])];
    return [...clips.slice(0, k), ...rolled, ...clips.slice(k + 2)];
  });

/** What it shows moves inside it: its keyframes come later (a slip); where it lies stays. */
export const slip: Trim = (timeline, id, by) =>
  onTrack(timeline, id, (clips, k) => {
    const clip = clips[k];
    const keyframes = Object.fromEntries(Object.entries(clip.keyframes ?? {}).map(([name, list]) => [name, list.map((keyframe) => ({ ...keyframe, at: keyframe.at + by }))]));
    return clips.map((each, j) => (j === k ? { ...clip, keyframes } : each));
  });

/** It moves along the track; the clips right before and after it give way or follow, so that the cuts move with it (a slide). One
 *  that is not right beside it stays and stops it. */
export const slide: Trim = (timeline, id, by) =>
  onTrack(timeline, id, (clips, k) => {
    const [before, clip, after] = [clips[k - 1], clips[k], clips[k + 1]];
    const left = neighbour(before, (other) => clip.start - endOf(other) <= ROUNDING);
    const right = neighbour(after, (other) => other.start - endOf(clip) <= ROUNDING);
    const earliest = !before ? 0 : left.touches ? before.start + SHORTEST : endOf(before);
    const latest = !after ? Infinity : (right.touches ? endOf(after) - SHORTEST : after.start) - clip.length;
    const moved = { ...clip, start: Math.min(latest, Math.max(earliest, clip.start + by)) };
    const gives = left.touches ? [endingAt(before, moved.start)] : left.list;
    const follows = right.touches ? [startingAt(after, endOf(moved))] : right.list;
    return [...clips.slice(0, Math.max(0, k - 1)), ...gives, moved, ...follows, ...clips.slice(k + 2)];
  });

/** A clip beside the one that slides: whether it is right beside it, and itself as a list (empty: there is none). */
function neighbour(clip: Clip | undefined, touches: (clip: Clip) => boolean): { touches: boolean; list: Clip[] } {
  return clip ? { touches: touches(clip), list: [clip] } : { touches: false, list: [] };
}

/** Without the clip; the clips after it on its track close the gap (a ripple delete). */
export function rippleDelete(timeline: Timeline, id: number): Timeline {
  const found = findClip(timeline, id);
  if (!found) return timeline;
  const { clip, target } = found;
  return withTrack(withoutClip(timeline, id), target, (clips) => shiftedFrom(clips, endOf(clip) - ROUNDING, -clip.length));
}

/** `clips` of which those that start at `from` or later are `by` seconds later. */
export function shiftedFrom(clips: readonly Clip[], from: number, by: number): Clip[] {
  return clips.map((clip) => (clip.start >= from ? { ...clip, start: Math.max(0, clip.start + by) } : clip));
}

/** The clip `id` made anew by `change`; the clips after it on its track move with its end. */
function rippled(timeline: Timeline, id: number, change: (clip: Clip) => Clip): Timeline {
  return onTrack(timeline, id, (clips, k) => {
    const changed = change(clips[k]);
    const by = endOf(changed) - endOf(clips[k]);
    return [...clips.slice(0, k), changed, ...shiftedFrom(clips.slice(k + 1), -Infinity, by)];
  });
}

/** The track of the clip `id` with other clips: `change` gets them in order and the clip's place among them. */
function onTrack(timeline: Timeline, id: number, change: (clips: Clip[], k: number) => Clip[]): Timeline {
  const found = findClip(timeline, id);
  if (!found) return timeline;
  const clips = clipsOn(timeline, found.target);
  return withTrack(timeline, found.target, () => change([...clips], clips.findIndex((clip) => clip.id === id)));
}

/** The cut nearest to `time` on `target`: where a clip starts (`coming`), or ends (where one ends and the next starts: the next). */
export function cutNear(timeline: Timeline, target: TrackTarget, time: number): { at: number; clip: Clip; coming: boolean } | null {
  const cuts = clipsOn(timeline, target).flatMap((clip) => [
    { at: clip.start, clip, coming: true },
    { at: endOf(clip), clip, coming: false },
  ]);
  return cuts.reduce<{ at: number; clip: Clip; coming: boolean } | null>((best, cut) => (!best || Math.abs(cut.at - time) <= Math.abs(best.at - time) + ROUNDING ? cut : best), null);
}
