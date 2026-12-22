import type { Clip, Timeline, TrackTarget } from "../../../../generated/index.ts";
import { withClip, withTrack, withoutClip } from "./placing.ts";
import { endOf } from "./room.ts";
import { clipAt, clipsOn } from "./tracks.ts";
import { cutNear, shiftedFrom } from "./trims.ts";

/** How a clip from the source goes into the timeline, as the Speed Editor's keys say (Resolve's edits). */
export type SourceEdit = "smartInsert" | "append" | "rippleOverwrite" | "sourceOverwrite" | "placeOnTop";

/** Where the clip from the source goes: its track, the one above it (a key of the same ME; null: none), and the moment. */
export interface SourcePlace {
  readonly target: TrackTarget;
  readonly above: TrackTarget | null;
  readonly at: number;
}

/** `timeline` with `clip` (its `start` is set here) put in as `edit` says. */
export function withSourceClip(timeline: Timeline, clip: Clip, edit: SourceEdit, { target, above, at }: SourcePlace): { timeline: Timeline; clip: Clip } {
  const put = (on: TrackTarget, start: number, before = timeline) => {
    const placed = { ...clip, start: Math.max(0, start) };
    return { timeline: withClip(before, on, placed), clip: placed };
  };
  switch (edit) {
    case "append":
      return put(target, Math.max(0, ...clipsOn(timeline, target).map(endOf)));
    case "smartInsert": {
      const start = cutNear(timeline, target, at)?.at ?? at;
      return put(target, start, withTrack(timeline, target, (clips) => shiftedFrom(clips, start, clip.length)));
    }
    case "rippleOverwrite": {
      const old = clipAt(timeline, target, at);
      if (!old) return put(target, at);
      const rest = withTrack(withoutClip(timeline, old.id), target, (clips) => shiftedFrom(clips, endOf(old), clip.length - old.length));
      return put(target, old.start, rest);
    }
    case "sourceOverwrite":
      return put(target, at);
    case "placeOnTop":
      return put(above ?? target, at);
  }
}
