import type { Timeline } from "../../../../generated/index.ts";
import { endOf } from "../tracks/room.ts";
import { allClips } from "../tracks/tracks.ts";

/** What attracts a dragged edge. */
export interface Magnet {
  /** From how far (seconds); 0: nothing attracts. */
  readonly reach: number;
  readonly playhead: number;
  /** Whole seconds attract too. */
  readonly seconds: boolean;
  /** The beat nearest to a moment, which attracts instead of the whole seconds (null: no song is there). */
  readonly beat?: (time: number) => number | null;
}

/** Where something goes, and the edge that attracted it (null: none, it is where the pointer is). */
export interface Snapped {
  readonly time: number;
  readonly line: number | null;
}

/** The edges of the clips and songs but the one that moves. */
export function edgesBesides(timeline: Timeline, moving: { clip?: number; song?: number }): number[] {
  const clips = allClips(timeline).filter((clip) => clip.id !== moving.clip);
  const songs = timeline.songs.filter((song) => song.id !== moving.song);
  return [...clips, ...songs].flatMap((piece) => [piece.start, endOf(piece)]);
}

/** `time` at the nearest of `edges`, the start, the playhead, a beat or a whole second, if one is near. */
export function snapped(magnet: Magnet, edges: readonly number[], time: number): Snapped {
  const free = { time: Math.max(0, time), line: null };
  if (!magnet.reach) return free;
  const all = [0, magnet.playhead, ...markNear(magnet, time), ...edges];
  const nearest = all.reduce((best, edge) => (Math.abs(edge - time) < Math.abs(best - time) ? edge : best));
  return Math.abs(nearest - time) <= magnet.reach ? { time: nearest, line: nearest } : free;
}

function markNear({ beat, seconds }: Magnet, time: number): number[] {
  const at = beat?.(time) ?? (seconds ? Math.round(time) : null);
  return at === null ? [] : [Math.max(0, at)];
}

/** Where a clip of `length` seconds goes that is held at `start`: its start or its end is attracted, whichever is nearer. */
export function placed(magnet: Magnet, edges: readonly number[], start: number, length: number): Snapped {
  const byStart = snapped(magnet, edges, start);
  const byEnd = snapped(magnet, edges, start + length);
  if (byEnd.line === null || byEnd.time < length) return byStart;
  const endIsNearer = Math.abs(byEnd.time - length - start) < Math.abs(byStart.time - start);
  return byStart.line === null || endIsNearer ? { time: byEnd.time - length, line: byEnd.line } : byStart;
}
