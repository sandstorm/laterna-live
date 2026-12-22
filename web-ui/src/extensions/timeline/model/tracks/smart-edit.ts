import type { Clip, Timeline, TrackTarget } from "../../../../generated/index.ts";
import type { Edit } from "./dissolves.ts";
import { endOf, ROUNDING } from "./room.ts";
import { clipsOn } from "./tracks.ts";

/**
 * The Smart Indicator, as in Resolve's cut page: the place where a clip starts or ends nearest the playhead, on which CUT, DIS,
 * the trims, ROLL and TRANS DUR act. Where one clip ends and the next starts it is one place with both.
 */
export interface SmartEdit {
  readonly target: TrackTarget;
  readonly at: number;
  /** the clip that ends here (null: none, a gap or the track's start before it) */
  readonly before: Clip | null;
  /** the clip that starts here (null: none) */
  readonly after: Clip | null;
}

/** The edit nearest `time` on `targets` (the earlier track first when two are as near); null: no clips. */
export function smartEdit(timeline: Timeline, targets: readonly TrackTarget[], time: number): SmartEdit | null {
  const all = targets.flatMap((target) => editsOf(timeline, target));
  return all.reduce<SmartEdit | null>((best, edit) => (!best || Math.abs(edit.at - time) < Math.abs(best.at - time) - ROUNDING ? edit : best), null);
}

/** The places of a track where clips start or end, in order. */
export function editsOf(timeline: Timeline, target: TrackTarget): SmartEdit[] {
  const clips = clipsOn(timeline, target);
  return clips.flatMap((clip, k): SmartEdit[] => {
    const before = clips[k - 1];
    const after = clips[k + 1];
    const touches = (a: Clip | undefined, b: Clip) => !!a && Math.abs(endOf(a) - b.start) <= 0.001;
    const start = touches(before, clip) ? [] : [{ target, at: clip.start, before: null, after: clip }];
    const end = { target, at: endOf(clip), before: clip, after: after && touches(clip, after) ? after : null };
    return [...start, end];
  });
}

/** The edit between two clips there, where a dissolve can be (null: a clip begins or ends alone). */
export function asEdit({ target, before, after }: SmartEdit): Edit | null {
  return before && after ? { target, before, clip: after } : null;
}
