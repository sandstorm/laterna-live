import type { Song, SongFile, Timeline } from "../../../../generated/index.ts";
import type { Dragged } from "../dragging/clip-drag.ts";
import { edgesBesides, placed, snapped, type Magnet } from "../dragging/magnet.ts";
import { endOf } from "../tracks/room.ts";
import { findSong, newSong, songEndingAt, songStartingAt, withSong } from "./songs.ts";

/** The shortest a song gets by trimming (seconds). */
const SHORTEST = 0.2;

export type SongPartHeld = "body" | "start" | "end";

/** A song in hand, as `ClipGrip`; `fileSeconds`: how long its file is, it cannot be longer (null: not known). */
export interface SongGrip {
  readonly song: number;
  readonly part: SongPartHeld;
  readonly offset: number;
  readonly fileSeconds: number | null;
}

export function songGrip(song: Song, part: SongPartHeld, time: number, fileSeconds: number | null): SongGrip {
  return { song: song.id, part, offset: time - (part === "end" ? endOf(song) : song.start), fileSeconds };
}

/** `before` with the song in hand dragged to `time`: the other songs give way. */
export function draggedSong(before: Timeline, grip: SongGrip, time: number, magnet: Magnet): Dragged {
  const song = findSong(before, grip.song);
  if (!song) return { timeline: before, line: null };
  // (its own beats go along with it)
  const own = { ...magnet, beat: undefined };
  const { song: moved, line } = dragged(song, grip, { time: time - grip.offset, edges: edgesBesides(before, { song: song.id }), magnet: own });
  return { timeline: withSong(before, moved), line };
}

function dragged(song: Song, { part, fileSeconds }: SongGrip, { time, edges, magnet }: { time: number; edges: number[]; magnet: Magnet }): { song: Song; line: number | null } {
  if (part === "body") {
    const to = placed(magnet, edges, time, song.length);
    return { song: { ...song, start: to.time }, line: to.line };
  }
  const to = snapped(magnet, edges, time);
  const [earliest, latest] = part === "end" ? [song.start + SHORTEST, song.start + (fileSeconds ?? Infinity) - song.from] : [Math.max(0, song.start - song.from), endOf(song) - SHORTEST];
  const at = Math.max(earliest, Math.min(latest, to.time));
  return { song: part === "end" ? songEndingAt(song, at) : songStartingAt(song, at), line: at === to.time ? to.line : null };
}

/** `before` with all of `file` as a new song `id`, its start at `time`. */
export function draggedFile(before: Timeline, id: number, file: SongFile, { time, magnet }: { time: number; magnet: Magnet }): Dragged {
  const song = newSong(id, file, time);
  const to = placed(magnet, edgesBesides(before, { song: id }), time, song.length);
  return { timeline: withSong(before, { ...song, start: to.time }), line: to.line };
}
