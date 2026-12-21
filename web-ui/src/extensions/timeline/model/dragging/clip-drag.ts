import type { Clip, Preset, Timeline, TrackTarget } from "../../../../generated/index.ts";
import { endingAt, startingAt, withClip } from "../tracks/placing.ts";
import { endOf } from "../tracks/room.ts";
import { clipAt, clipsOn, findClip } from "../tracks/tracks.ts";
import { edgesBesides, placed, snapped, type Magnet } from "./magnet.ts";

/** The shortest a clip gets by trimming (seconds). */
const SHORTEST = 0.2;
/** How long a new clip is (seconds). */
const NEW_LENGTH = 8;

/** What of a clip is dragged: all of it, an end, or the dot of a fade. */
export type ClipPart = "body" | "start" | "end" | "fade" | "fadeOut";

/** A clip in hand: `offset` is how far (seconds) the pointer was after what it drags when it was pressed. So a drag says where
 *  the clip goes, not by how much: it is the same drag on a timeline that others changed meanwhile. */
export interface ClipGrip {
  readonly clip: number;
  readonly part: ClipPart;
  readonly offset: number;
}

/** Where the pointer is: the moment, and the track (undefined: beside them). */
export interface DragPoint {
  readonly time: number;
  readonly target?: TrackTarget;
}

/** The timeline while something is dragged, and the edge that attracts it (null: none). */
export interface Dragged {
  readonly timeline: Timeline;
  readonly line: number | null;
}

export function gripOf(clip: Clip, part: ClipPart, time: number): ClipGrip {
  const held = { body: clip.start, start: clip.start, end: endOf(clip), fade: clip.start + clip.fade, fadeOut: endOf(clip) - clip.fadeOut }[part];
  return { clip: clip.id, part, offset: time - held };
}

/** `before` with the clip in hand dragged to `to`: its neighbours give way. */
export function draggedClip(before: Timeline, grip: ClipGrip, to: DragPoint, magnet: Magnet): Dragged {
  const found = findClip(before, grip.clip);
  if (!found) return { timeline: before, line: null };
  const time = to.time - grip.offset;
  const target = grip.part === "body" ? (to.target ?? found.target) : found.target;
  const { clip, line } = moved(found.clip, { part: grip.part, time, edges: edgesBesides(before, { clip: grip.clip }), magnet });
  return { timeline: withClip(before, target, clip), line };
}

function moved(clip: Clip, { part, time, edges, magnet }: { part: ClipPart; time: number; edges: number[]; magnet: Magnet }): { clip: Clip; line: number | null } {
  if (part === "fade") return { clip: { ...clip, fade: Math.min(clip.length - clip.fadeOut, Math.max(0, time - clip.start)) }, line: null };
  if (part === "fadeOut") return { clip: { ...clip, fadeOut: Math.min(clip.length - clip.fade, Math.max(0, endOf(clip) - time)) }, line: null };
  if (part === "body") {
    const to = placed(magnet, edges, time, clip.length);
    return { clip: { ...clip, start: to.time }, line: to.line };
  }
  const to = snapped(magnet, edges, time);
  if (part === "end") return { clip: endingAt(clip, Math.max(to.time, clip.start + SHORTEST)), line: to.line };
  return { clip: startingAt(clip, Math.min(to.time, Math.max(clip.start, endOf(clip) - SHORTEST))), line: to.line };
}

/** A scene to make a clip of. */
export interface SceneToAdd {
  readonly scene: string;
  /** The scene's own presets: the timeline gets a copy when it has none of the scene yet. */
  readonly presets: { readonly [slot: number]: Preset };
  /** What the clip follows; left out: the first there is. */
  readonly preset?: number;
}

/** `before` with a new clip `id` of the scene, its start at `to` (beside the tracks: without it). */
export function draggedScene(before: Timeline, id: number, scene: SceneToAdd, { to, magnet }: { to: DragPoint; magnet: Magnet }): Dragged {
  if (!to.target) return { timeline: before, line: null };
  const { timeline, clip } = newClip(before, id, scene);
  const { time, line } = placed(magnet, edgesBesides(before, { clip: id }), to.time, clip.length);
  return { timeline: withClip(timeline, to.target, { ...clip, start: time }), line };
}

/** `before` with a new clip `id` of the scene at `time`. An empty place is filled up to the next clip; over another one it takes
 *  its full length. */
export function withNewClip(before: Timeline, id: number, scene: SceneToAdd, { time, target }: { time: number; target: TrackTarget }): Timeline {
  const { timeline, clip } = newClip(before, id, scene);
  const later = clipsOn(before, target).filter((other) => other.start > time);
  const free = clipAt(before, target, time) ? Infinity : Math.min(Infinity, ...later.map((other) => other.start - time));
  return withClip(timeline, target, { ...clip, start: Math.max(0, time), length: Math.min(NEW_LENGTH, free) });
}

function newClip(before: Timeline, id: number, { scene, presets, preset }: SceneToAdd): { timeline: Timeline; clip: Clip } {
  const own = before.presets[scene];
  const slots = own ?? presets;
  const [first] = Object.keys(slots).map(Number).sort((a, b) => a - b);
  const slot = preset ?? first;
  const timeline = own || first === undefined ? before : { ...before, presets: { ...before.presets, [scene]: slots } };
  return { timeline, clip: { id, start: 0, length: NEW_LENGTH, scene, fade: 0, fadeOut: 0, ...(slot !== undefined && { preset: slot }) } };
}
