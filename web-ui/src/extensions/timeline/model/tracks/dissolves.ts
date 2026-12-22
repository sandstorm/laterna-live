import type { Clip, Timeline, TrackTarget } from "../../../../generated/index.ts";
import { songAt } from "../songs/songs.ts";
import { endOf, ROUNDING } from "./room.ts";
import { clipsOn, findClip, sameTarget } from "./tracks.ts";
import { withTrack } from "./placing.ts";

/** Two clips this close (seconds) follow each other: an edit, where a dissolve can be (track.rs). */
const TOUCHING = 0.001;
/** A dissolve's length goes by quarter beats when it snaps. */
const STEPS_PER_BEAT = 4;
/** How long a dissolve is without a song (seconds). */
const DEFAULT_SECONDS = 1;
/** A smooth cut is this many frames long. */
const SMOOTH_FRAMES = 2;

/** An edit between two clips on a track: the clip after it names it. */
export interface Edit {
  readonly target: TrackTarget;
  /** the clip after the edit, which has the dissolve */
  readonly clip: Clip;
  readonly before: Clip;
}

/** How a dissolve's length is measured where it is: by beats of the song there (snapping), else by frames. */
export interface Measure {
  readonly snaps: boolean;
  readonly frameRate: number;
}

export function dissolveOf(clip: Clip): number {
  return clip.dissolve ?? 0;
}

/** The moment a clip is seen first: its start, or half its dissolve before. */
export function seenFrom(clip: Clip): number {
  return clip.start - dissolveOf(clip) / 2;
}

/** The edits of a track: every clip that follows the one before it without a gap. */
export function editsOn(timeline: Timeline, target: TrackTarget): Edit[] {
  const clips = clipsOn(timeline, target);
  return clips.slice(1).flatMap((clip, k) => (follows(clips[k], clip) ? [{ target, clip, before: clips[k] }] : []));
}

/** The edit whose clip after it is `id` (null: that clip has none before it). */
export function editOf(timeline: Timeline, id: number | null): Edit | null {
  const found = findClip(timeline, id);
  return (found && editsOn(timeline, found.target).find((edit) => edit.clip.id === id)) ?? null;
}

/** Of the edits on `targets` that `fits`, the one nearest to `time`. */
export function editNear(timeline: Timeline, targets: readonly TrackTarget[], time: number, fits: (edit: Edit) => boolean = () => true): Edit | null {
  const all = targets.flatMap((target) => editsOn(timeline, target)).filter(fits);
  return all.reduce<Edit | null>((best, edit) => (!best || Math.abs(edit.clip.start - time) < Math.abs(best.clip.start - time) ? edit : best), null);
}

/** The longest dissolve the edit can have: half of it in each clip, beside a dissolve at the clip's other end. */
export function longestDissolve(timeline: Timeline, edit: Edit): number {
  const after = editsOn(timeline, edit.target).find((other) => other.before.id === edit.clip.id);
  const roomBefore = edit.before.length - edit.before.fade - dissolveOf(edit.before) / 2;
  const roomAfter = edit.clip.length - edit.clip.fadeOut - (after ? dissolveOf(after.clip) / 2 : 0);
  return Math.max(0, 2 * Math.min(roomBefore, roomAfter));
}

/** The timeline with a dissolve of `length` seconds on the edit (as long as the clips allow; 0: a cut). The clip after the edit
 *  has no fade then, the one before no fade out. */
export function withDissolve(timeline: Timeline, edit: Edit, length: number): Timeline {
  const dissolve = Math.max(0, Math.min(length, longestDissolve(timeline, edit)));
  const change = (clip: Clip): Clip => {
    if (clip.id === edit.clip.id) return dissolve > 0 ? { ...clip, fade: 0, dissolve } : withoutDissolve(clip);
    return clip.id === edit.before.id && dissolve > 0 ? { ...clip, fadeOut: 0 } : clip;
  };
  return withTrack(timeline, edit.target, (clips) => clips.map(change));
}

/** Only dissolves that can be: on an edit, as long as its clips allow (what a drag left of them; the show refuses others). */
export function withFittingDissolves(timeline: Timeline): Timeline {
  const hasDissolve = timeline.tracks.some(({ clips }) => clips.some((clip) => dissolveOf(clip) > 0));
  if (!hasDissolve) return timeline;
  return timeline.tracks.reduce((now, { target, clips }) => clips.filter((clip) => dissolveOf(clip) > 0).reduce((then, clip) => fitted(then, target, clip.id), now), timeline);
}

function fitted(timeline: Timeline, target: TrackTarget, id: number): Timeline {
  const edit = editsOn(timeline, target).find((each) => each.clip.id === id);
  if (edit) return withDissolve(timeline, edit, dissolveOf(edit.clip));
  return withTrack(timeline, target, (clips) => clips.map((clip) => (clip.id === id ? withoutDissolve(clip) : clip)));
}

/** A dissolve's length as the edit takes it: by whole steps (`stepAt`), at least one. */
export function measured(timeline: Timeline, edit: Edit, length: number, measure: Measure): number {
  const step = stepAt(timeline, edit, measure);
  return Math.max(step, Math.round(length / step) * step);
}

/** A dissolve's step at the edit: a quarter beat of the song there when it snaps, else a frame. */
export function stepAt(timeline: Timeline, edit: Edit, { snaps, frameRate }: Measure): number {
  const beat = snaps ? beatSecondsAt(timeline, edit.clip.start) : null;
  return beat ? beat / STEPS_PER_BEAT : 1 / frameRate;
}

/** A new dissolve's length: a beat of the song there when it snaps, else a second. */
export function defaultDissolve(timeline: Timeline, edit: Edit, { snaps }: Measure): number {
  return (snaps && beatSecondsAt(timeline, edit.clip.start)) || DEFAULT_SECONDS;
}

/** A smooth cut's length: two frames. */
export function smoothCut({ frameRate }: Measure): number {
  return SMOOTH_FRAMES / frameRate;
}

/** The seconds of one beat of the song at `time` (null: none plays there). */
export function beatSecondsAt(timeline: Timeline, time: number): number | null {
  const song = songAt(timeline, time - ROUNDING) ?? songAt(timeline, time);
  return song ? 60 / song.grid.bpm : null;
}

export function isSameEdit(a: Edit | null, b: Edit | null): boolean {
  return !!a && !!b && a.clip.id === b.clip.id && sameTarget(a.target, b.target);
}

function follows(before: Clip, clip: Clip): boolean {
  return clip.start - endOf(before) < TOUCHING;
}

function withoutDissolve(clip: Clip): Clip {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}
