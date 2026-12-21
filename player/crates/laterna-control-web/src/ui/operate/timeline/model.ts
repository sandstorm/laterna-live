// A timeline as a value, and what an operator does to it: clips put, moved, trimmed, split; a clip's values, presets and
// keyframes. Every function gives a new timeline and leaves the old one alone; `edits` says what the show has to be told.
import { sortedJson } from "../../common.ts";
import type { Clip, Ease, Keyframe, Param, ParamValue, Preset, Timeline, TimelineEdit, Track, TrackTarget } from "../../generated/index.ts";

/** two moments this close (seconds) are the same one */
const SAME = 0.001;
/** the shortest a clip gets by trimming (seconds) */
export const SHORTEST = 0.2;
/** a keyframe this close to the playhead (seconds) is the one there */
const NEAR = 0.03;

export const sameTarget = (a: TrackTarget, b: TrackTarget): boolean => a.me === b.me && (a.dsk ?? null) === (b.dsk ?? null);
export const endOf = (clip: Clip): number => clip.start + clip.length;

export function clipsOn(timeline: Timeline, target: TrackTarget): Clip[] {
  return timeline.tracks.find((track) => sameTarget(track.target, target))?.clips ?? [];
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
  return clipsOn(timeline, target).find((clip) => time >= clip.start - SAME && time < endOf(clip) - SAME);
}

/** Where the last clip or song ends. */
export function endOfAll(timeline: Timeline): number {
  return Math.max(0, ...timeline.tracks.flatMap((track) => track.clips.map(endOf)), ...timeline.songs.map((song) => song.start + song.length));
}

/** A number for a new clip that no other one has; `like`: always the same one for the same clip and timeline (a clip split
 *  again and again while another is dragged over it must not become a new one each time: the show would load it again). */
export function freshId(timeline: Timeline, like?: number): number {
  const taken = new Set(timeline.tracks.flatMap((track) => track.clips.map((clip) => clip.id)));
  let id = like === undefined ? Math.floor(Math.random() * 0xffffffff) : (Math.imul(like, 2654435761) + 1) >>> 0;
  while (taken.has(id)) id = (id + 1) >>> 0;
  return id;
}

/** The part `x` (0..1) of the way from `a` to `b`, as the show does it (laterna-core's keyframes.rs). */
function between(a: ParamValue, b: ParamValue, x: number): ParamValue {
  if (typeof a === "number" && typeof b === "number") return a + (b - a) * x;
  if (Array.isArray(a) && Array.isArray(b) && a.length === b.length) return a.map((v, i) => v + (b[i] - v) * x) as ParamValue;
  return a;
}

const progress: Record<Ease, (x: number) => number> = { soft: (x) => x * x * (3 - 2 * x), line: (x) => x, hold: () => 0 };

/** What `keyframes` (at least one) say `at` seconds after the clip's start; `steps`: only jumps (a choice). */
export function keyedValue(keyframes: Keyframe[], at: number, steps = false): ParamValue {
  const next = keyframes.findIndex((keyframe) => keyframe.at > at);
  if (next === 0) return keyframes[0].value;
  const from = keyframes[next < 0 ? keyframes.length - 1 : next - 1];
  const to = keyframes[next];
  if (!to || steps) return from.value;
  return between(from.value, to.value, progress[from.ease]((at - from.at) / (to.at - from.at)));
}

export const keyframesOf = (clip: Clip, name: string): Keyframe[] => clip.keyframes?.[name] ?? [];

/** The preset the clip follows. */
export function presetOf(timeline: Timeline, clip: Clip): Preset | undefined {
  return clip.preset === undefined ? undefined : timeline.presets[clip.scene]?.[clip.preset];
}

/** The clip sets the value itself. */
export function sets(clip: Clip, name: string): boolean {
  return clip.values?.[name] !== undefined || keyframesOf(clip, name).length > 0;
}

/** A value of the clip, `at` seconds after its start. */
export function valueOf(timeline: Timeline, clip: Clip, param: Param, at: number): ParamValue {
  const keyframes = keyframesOf(clip, param.name);
  if (keyframes.length) return keyedValue(keyframes, at, param.kind === "choice");
  return clip.values?.[param.name] ?? presetOf(timeline, clip)?.values[param.name] ?? param.default;
}

/** The keyframe at the playhead. */
export function keyframeAt(clip: Clip, name: string, at: number): Keyframe | undefined {
  return keyframesOf(clip, name).find((keyframe) => Math.abs(keyframe.at - at) < NEAR);
}

const without = <T>(record: Record<string, T> | undefined, name: string): Record<string, T> => Object.fromEntries(Object.entries(record ?? {}).filter(([key]) => key !== name));

function withKeyframes(clip: Clip, name: string, keyframes: Keyframe[]): Clip {
  const others = without(clip.keyframes, name);
  return { ...clip, keyframes: keyframes.length ? { ...others, [name]: [...keyframes].sort((a, b) => a.at - b.at) } : others };
}

/** The clip with a keyframe for `value` at `at`; the one there gets it. */
export function withKeyframe(clip: Clip, name: string, at: number, value: ParamValue): Clip {
  const there = keyframeAt(clip, name, at);
  const others = keyframesOf(clip, name).filter((keyframe) => keyframe !== there);
  return withKeyframes(clip, name, [...others, { at: there?.at ?? at, ease: there?.ease ?? "soft", value }]);
}

/** The clip without the keyframe at `at`; without its last one the value stays as it was. */
export function withoutKeyframe(clip: Clip, name: string, at: number): Clip {
  const there = keyframeAt(clip, name, at);
  if (!there) return clip;
  const others = keyframesOf(clip, name).filter((keyframe) => keyframe !== there);
  const next = withKeyframes(clip, name, others);
  return others.length ? next : { ...next, values: { ...next.values, [name]: there.value } };
}

/** The clip with `value`: as a keyframe at `at` if the value moves, else for all of the clip. */
export function withValue(clip: Clip, name: string, at: number, value: ParamValue): Clip {
  return keyframesOf(clip, name).length ? withKeyframe(clip, name, at, value) : { ...clip, values: { ...clip.values, [name]: value } };
}

/** The clip follows its preset again with `name`. */
export function followingPreset(clip: Clip, name: string): Clip {
  return { ...clip, values: without(clip.values, name), keyframes: without(clip.keyframes, name) };
}

/** The clip from `start` on, its end where it was; its keyframes stay where they are in the timeline. */
export function startingAt(clip: Clip, start: number): Clip {
  const by = start - clip.start;
  const moved = Object.entries(clip.keyframes ?? {}).map(([name, keyframes]) => [name, keyframes.map((keyframe) => ({ ...keyframe, at: keyframe.at - by }))]);
  return { ...clip, start, length: clip.length - by, fade: by > 0 ? 0 : clip.fade, keyframes: Object.fromEntries(moved) };
}

/** `track`'s clips without anything from `from` to `to`: they are trimmed, split, or gone. */
function cleared(timeline: Timeline, clips: Clip[], from: number, to: number): Clip[] {
  return clips.flatMap((clip) => {
    if (endOf(clip) <= from + SAME || clip.start >= to - SAME) return [clip];
    const before = clip.start < from - SAME ? [{ ...clip, length: from - clip.start, fade: Math.min(clip.fade, from - clip.start) }] : [];
    if (endOf(clip) <= to + SAME) return before;
    const after = startingAt(clip, to);
    return [...before, before.length ? { ...after, id: freshId(timeline, clip.id) } : after];
  });
}

/** The timeline without the clip `id`. */
export function withoutClip(timeline: Timeline, id: number): Timeline {
  return { ...timeline, tracks: timeline.tracks.map((track) => ({ ...track, clips: track.clips.filter((clip) => clip.id !== id) })) };
}

/** The timeline with `clip` on `target`, new or in place of the one with its number; the clips there make room. */
export function withClip(timeline: Timeline, target: TrackTarget, clip: Clip): Timeline {
  const rest = withoutClip(timeline, clip.id);
  const put = (track: Track): Track => {
    const clips = [...cleared(timeline, track.clips, clip.start, endOf(clip)), clip].sort((a, b) => a.start - b.start);
    return { ...track, clips };
  };
  const there = rest.tracks.some((track) => sameTarget(track.target, target));
  const tracks = there ? rest.tracks : [...rest.tracks, { target, clips: [] }];
  return { ...rest, tracks: tracks.map((track) => (sameTarget(track.target, target) ? put(track) : track)) };
}

/** The clip `id` in two at `time` (outside of it: nothing happens). */
export function split(timeline: Timeline, id: number, time: number): Timeline {
  const found = findClip(timeline, id);
  if (!found || time <= found.clip.start + SAME || time >= endOf(found.clip) - SAME) return timeline;
  const { clip, target } = found;
  const second = { ...startingAt(clip, time), id: freshId(timeline, clip.id) };
  const first = { ...clip, length: time - clip.start, fade: Math.min(clip.fade, time - clip.start) };
  return withClip(withClip(timeline, target, first), target, second);
}

/** The timeline with `preset` in a slot of a scene. */
export function withPreset(timeline: Timeline, scene: string, slot: number, preset: Preset): Timeline {
  return { ...timeline, presets: { ...timeline.presets, [scene]: { ...timeline.presets[scene], [slot]: preset } } };
}

/** The clip's values at `at` kept as preset `slot`, which it follows then. In its own slot what it does not set itself, and
 *  what the beat moves, stays. */
export function storingPreset(timeline: Timeline, id: number, slot: number, params: Param[], at: number): Timeline {
  const found = findClip(timeline, id);
  if (!found) return timeline;
  const { clip, target } = found;
  const values = Object.fromEntries(params.filter((param) => param.kind !== "event").map((param) => [param.name, valueOf(timeline, clip, param, at)]));
  const followed = presetOf(timeline, clip);
  const moves = Object.entries(followed?.animations ?? {}).filter(([name]) => !sets(clip, name));
  const preset: Preset = { ...followed, values, animations: Object.fromEntries(moves) };
  return withClip(withPreset(timeline, clip.scene, slot, preset), target, { ...clip, preset: slot, values: {} });
}

/** What makes `after` of `before`: only the clips and presets that differ. (Songs: once there are some.) */
export function edits(before: Timeline, after: Timeline): TimelineEdit[] {
  const known = (timeline: Timeline) => new Map(timeline.tracks.flatMap(({ target, clips }) => clips.map((clip) => [clip.id, { target, clip }] as const)));
  const [old, now] = [known(before), known(after)];
  const list: TimelineEdit[] = [];
  for (const id of old.keys()) if (!now.has(id)) list.push({ do: "removeClip", id });
  for (const [id, { target, clip }] of now) {
    const was = old.get(id);
    if (!was || was.clip !== clip && sortedJson(was.clip) !== sortedJson(clip) || !sameTarget(was.target, target)) list.push({ do: "putClip", target, clip });
  }
  for (const scene of new Set([...Object.keys(before.presets), ...Object.keys(after.presets)])) {
    const [a, b] = [before.presets[scene] ?? {}, after.presets[scene] ?? {}];
    for (const slot of new Set([...Object.keys(a), ...Object.keys(b)].map(Number))) {
      if (sortedJson(a[slot] ?? null) !== sortedJson(b[slot] ?? null)) list.push({ do: "setPreset", scene, slot, preset: b[slot] ?? null });
    }
  }
  return list;
}

/** The clip as it is, the others too (as the show does it: a list of edits says where each of them is). */
function put(timeline: Timeline, target: TrackTarget, clip: Clip): Timeline {
  const rest = withoutClip(timeline, clip.id);
  const tracks = rest.tracks.some((track) => sameTarget(track.target, target)) ? rest.tracks : [...rest.tracks, { target, clips: [] }];
  const withIt = (clips: Clip[]) => [...clips, clip].sort((a, b) => a.start - b.start);
  return { ...rest, tracks: tracks.map((track) => (sameTarget(track.target, target) ? { ...track, clips: withIt(track.clips) } : track)) };
}

/** The timeline after `list` (as edits() makes them), before the show has carried it out. */
export function edited(timeline: Timeline, list: TimelineEdit[]): Timeline {
  let next = timeline;
  for (const edit of list) if (edit.do === "removeClip") next = withoutClip(next, edit.id);
  for (const edit of list) {
    if (edit.do === "putClip") next = put(next, edit.target, edit.clip);
    if (edit.do === "setPreset") {
      const slots = without(next.presets[edit.scene] as Record<string, Preset>, String(edit.slot));
      next = { ...next, presets: { ...next.presets, [edit.scene]: edit.preset ? { ...slots, [edit.slot]: edit.preset } : slots } };
    }
  }
  return next;
}
