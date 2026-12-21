import type { BeatGrid, Song, SongFile, Timeline } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { endOf, freeId, makingRoom, NOTHING, type Cut } from "../tracks/room.ts";

/** The tempo of a song without a clear beat, until somebody sets it. */
const USUAL_BPM = 120;

/** A song from `start` on, its end where it was: it plays what it played then. */
export function songStartingAt(song: Song, start: number): Song {
  const by = start - song.start;
  return { ...song, start, from: Math.max(0, song.from + by), length: song.length - by };
}

export function songEndingAt(song: Song, end: number): Song {
  return { ...song, length: end - song.start };
}

const CUT: Cut<Song> = { startingAt: songStartingAt, endingAt: songEndingAt };

export function findSong(timeline: Timeline, id: number | null): Song | undefined {
  return timeline.songs.find((song) => song.id === id);
}

export function songAt(timeline: Timeline, time: number): Song | undefined {
  return timeline.songs.find((song) => time >= song.start && time < endOf(song));
}

/** The timeline with `song`, new or in place of the one with its number. One plays after the other: those in its place are
 *  trimmed, split, or gone. */
export function withSong(timeline: Timeline, song: Song): Timeline {
  const others = timeline.songs.filter((other) => other.id !== song.id);
  const taken = new Set([...timeline.songs.map(({ id }) => id), song.id]);
  return { ...timeline, songs: makingRoom(others, song, CUT, taken) };
}

export function withoutSong(timeline: Timeline, id: number): Timeline {
  return { ...timeline, songs: timeline.songs.filter((song) => song.id !== id) };
}

/** The song `id` changed by `change` (its place and length stay: nothing makes room). */
export function withChangedSong(timeline: Timeline, id: number, change: (song: Song) => Song): Timeline {
  return { ...timeline, songs: timeline.songs.map((song) => (song.id === id ? change(song) : song)) };
}

/** The song `id` in two at `time` (outside of it: nothing happens); it is heard as before. */
export function splitSong(timeline: Timeline, id: number, time: number): Timeline {
  const song = findSong(timeline, id);
  if (!song || time <= song.start + NOTHING || time >= endOf(song) - NOTHING) return timeline;
  return withSong(timeline, { ...songStartingAt(song, time), id: freshSongId(timeline, id) });
}

export function freshSongId(timeline: Timeline, like?: number): number {
  return freeId(new Set(timeline.songs.map((song) => song.id)), like);
}

/** All of a sound file as a song, with the beat that was found in it. */
export function newSong(id: number, { file, seconds, beat }: SongFile, start: number): Song {
  const grid: BeatGrid = beat ? { ...beat, pins: [] } : { bpm: USUAL_BPM, first: 0, pins: [] };
  return { id, file, start: Math.max(0, start), from: 0, length: seconds ?? 0, grid, parts: [] };
}

/** Whether a sound file can be made a song: it is read, and its beat was looked for. */
export function isReady({ seconds, looking }: SongFile): boolean {
  return seconds !== null && !looking;
}

/** What makes the songs of `after` of those in `before`. */
export function songEdits(before: Timeline, after: Timeline) {
  const removed = before.songs.filter((song) => !findSong(after, song.id)).map(({ id }) => ({ do: "removeSong" as const, id }));
  const put = after.songs.filter((song) => !sameJson(findSong(before, song.id) ?? null, song)).map((song) => ({ do: "putSong" as const, song }));
  return [...removed, ...put];
}
