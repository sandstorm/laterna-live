import type { Clip, Preset, Timeline, TimelineEdit } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { findSong, songEdits, withoutSong } from "../songs/songs.ts";
import { findClip, sameTarget } from "./tracks.ts";
import { withoutClip, withTrack } from "./placing.ts";

/** What makes `after` of `before`: every clip, song and preset that differs, as it is then. */
export function edits(before: Timeline, after: Timeline): TimelineEdit[] {
  return [...clipEdits(before, after), ...songEdits(before, after), ...presetEdits(before, after)];
}

/** The timeline after `list`, as the show carries it out: nothing makes room. */
export function applied(timeline: Timeline, list: readonly TimelineEdit[]): Timeline {
  return list.reduce(withEdit, timeline);
}

/** What puts everything that `list` changes back to how it is in `before`. */
export function takingBack(before: Timeline, list: readonly TimelineEdit[]): TimelineEdit[] {
  return list.flatMap((edit): TimelineEdit[] => {
    if (edit.do === "setPreset") return [{ ...edit, preset: before.presets[edit.scene]?.[edit.slot] ?? null }];
    if (edit.do === "putSong" || edit.do === "removeSong") {
      const id = edit.do === "putSong" ? edit.song.id : edit.id;
      const song = findSong(before, id);
      return [song ? { do: "putSong", song } : { do: "removeSong", id }];
    }
    const id = edit.do === "putClip" ? edit.clip.id : edit.id;
    const was = findClip(before, id);
    return [was ? { do: "putClip", ...was } : { do: "removeClip", id }];
  });
}

function clipEdits(before: Timeline, after: Timeline): TimelineEdit[] {
  const [old, now] = [byId(before), byId(after)];
  const removed = [...old.keys()].filter((id) => !now.has(id)).map((id): TimelineEdit => ({ do: "removeClip", id }));
  const isAsBefore = ({ target, clip }: Placed) => {
    const was = old.get(clip.id);
    return !!was && sameTarget(was.target, target) && isSame(was.clip, clip);
  };
  const put = [...now.values()].filter((placed) => !isAsBefore(placed)).map((placed): TimelineEdit => ({ do: "putClip", ...placed }));
  return [...removed, ...put];
}

type Placed = { target: Timeline["tracks"][number]["target"]; clip: Clip };

function byId(timeline: Timeline): Map<number, Placed> {
  return new Map(timeline.tracks.flatMap(({ target, clips }) => clips.map((clip) => [clip.id, { target, clip }] as const)));
}

function presetEdits(before: Timeline, after: Timeline): TimelineEdit[] {
  return keysOf(before.presets, after.presets).flatMap((scene) => {
    const [old, now] = [before.presets[scene] ?? {}, after.presets[scene] ?? {}];
    const changed = keysOf(old, now).map(Number).filter((slot) => !isSame(old[slot] ?? {}, now[slot] ?? {}));
    return changed.map((slot): TimelineEdit => ({ do: "setPreset", scene, slot, preset: now[slot] ?? null }));
  });
}

/** (The show leaves out what is empty: a clip without keyframes has none, or an empty list of them.) */
function isSame(a: object, b: object): boolean {
  return sameJson(withoutEmpty(a), withoutEmpty(b));
}

function withoutEmpty(record: object): object {
  const isEmpty = (value: unknown) => value === undefined || (typeof value === "object" && value !== null && !Object.keys(value).length);
  return Object.fromEntries(Object.entries(record).filter(([, value]) => !isEmpty(value)));
}

function keysOf(a: object, b: object): string[] {
  return [...new Set([...Object.keys(a), ...Object.keys(b)])];
}

function withEdit(timeline: Timeline, edit: TimelineEdit): Timeline {
  switch (edit.do) {
    case "removeClip":
      return withoutClip(timeline, edit.id);
    case "putClip":
      return withTrack(withoutClip(timeline, edit.clip.id), edit.target, (clips) => [...clips, edit.clip]);
    case "putSong":
      return { ...timeline, songs: [...withoutSong(timeline, edit.song.id).songs, edit.song].sort((a, b) => a.start - b.start) };
    case "removeSong":
      return withoutSong(timeline, edit.id);
    case "setPreset":
      return withPreset(timeline, edit);
  }
}

/** The timeline with `preset` in a slot of a scene (null: the slot is empty). */
export function withPreset(timeline: Timeline, { scene, slot, preset }: { scene: string; slot: number; preset: Preset | null }): Timeline {
  const { [slot]: _old, ...others } = timeline.presets[scene] ?? {};
  return { ...timeline, presets: { ...timeline.presets, [scene]: preset ? { ...others, [slot]: preset } : others } };
}
