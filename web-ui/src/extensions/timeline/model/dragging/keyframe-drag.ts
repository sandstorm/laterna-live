import type { Clip, ParamValue, Timeline } from "../../../../generated/index.ts";
import { withClip } from "../tracks/placing.ts";
import { endOf } from "../tracks/room.ts";
import { findClip } from "../tracks/tracks.ts";
import { movingKeyframe } from "../values/keyframes.ts";
import type { Dragged } from "./clip-drag.ts";
import { edgesBesides, snapped, type Magnet } from "./magnet.ts";

/** A keyframe in hand: the value `name` of a clip, `from` seconds after its start when it was pressed. */
export interface KeyframeGrip {
  readonly clip: number;
  readonly name: string;
  readonly from: number;
}

/** The clip `id` changed by `change`, in its place. */
export function withChangedClip(timeline: Timeline, id: number, change: (clip: Clip) => Clip): Timeline {
  const found = findClip(timeline, id);
  return found ? withClip(timeline, found.target, change(found.clip)) : timeline;
}

/** `before` with the keyframe in hand at `time` and with `value` (left out: its own). It stays in its clip; the clips' edges and
 *  the keyframes of the clip's other values attract it. `at`: where it is then, after the clip's start. */
export function draggedKeyframe(before: Timeline, grip: KeyframeGrip, to: { time: number; value?: ParamValue }, magnet: Magnet): Dragged & { at: number } {
  const clip = findClip(before, grip.clip)?.clip;
  if (!clip) return { timeline: before, line: null, at: grip.from };
  const { time, line } = snapped(magnet, [...edgesBesides(before, {}), ...otherMoments(clip, grip.name)], to.time);
  const inClip = Math.min(endOf(clip), Math.max(clip.start, time));
  const at = Math.min(clip.length, Math.max(0, inClip - clip.start));
  const move = { from: grip.from, at, value: to.value };
  return { timeline: withChangedClip(before, clip.id, (now) => movingKeyframe(now, grip.name, move)), line: inClip === time ? line : null, at };
}

function otherMoments(clip: Clip, name: string): number[] {
  const others = Object.entries(clip.keyframes ?? {}).filter(([other]) => other !== name);
  return others.flatMap(([, keyframes]) => keyframes.map(({ at }) => clip.start + at));
}
