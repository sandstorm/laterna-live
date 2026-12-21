import type { BeatGrid, Pin, Song } from "../../../../generated/index.ts";
import { endOf } from "../tracks/room.ts";

/** Bars have four beats. */
const BAR = 4;
const TEMPO = { min: 30, max: 300 };

/** The beat at `at` seconds of the file: 4.5 is half a beat into the second bar (as beat_grid.rs has it). */
export function beatAt(grid: BeatGrid, at: number): number {
  const { from, seconds } = around(grid, (pin) => pin.at <= at);
  return from.beat + (at - from.at) / seconds;
}

/** When `beat` is, in seconds of the file. */
export function timeOfBeat(grid: BeatGrid, beat: number): number {
  const { from, seconds } = around(grid, (pin) => pin.beat <= beat);
  return from.at + (beat - from.beat) * seconds;
}

/** The last fixed beat that is `before`, and how long a beat is from there on. */
function around({ bpm, first, pins }: BeatGrid, before: (pin: Pin) => boolean): { from: Pin; seconds: number } {
  const start = { beat: 0, at: first };
  const passed = before(start) ? pins.filter(before) : [];
  const from = passed.at(-1) ?? start;
  const to = before(start) ? pins[passed.length] : undefined;
  return { from, seconds: to ? (to.at - from.at) / (to.beat - from.beat) : 60 / bpm };
}

/** The moment (of the timeline) of the song's beat that is nearest to `time`. */
export function nearestBeat(song: Song, time: number): number {
  const at = time - song.start + song.from;
  return timeOfBeat(song.grid, Math.round(beatAt(song.grid, at))) - song.from + song.start;
}

/** Where the song's bars begin, in seconds after its start: all, or every second, fourth, … so that they are at least `apart`
 *  seconds from each other. */
export function barsOf(song: Song, apart: number): number[] {
  let every = BAR;
  while ((every * 60) / song.grid.bpm < apart) every *= 2;
  return marksOf(song, every);
}

/** When the song's beats are, in seconds after its start; none if they are closer than `apart` seconds. */
export function beatsOf(song: Song, apart: number): number[] {
  return 60 / song.grid.bpm < apart ? [] : marksOf(song, 1);
}

/** The number of the bar that begins `at` seconds after the song's start: 1 is the first (before it: 0, -1, …). */
export function barNumber(song: Song, at: number): number {
  return Math.round(beatAt(song.grid, song.from + at) / BAR) + 1;
}

/** When every `every`th beat is, in seconds after the song's start. */
function marksOf(song: Song, every: number): number[] {
  const [first, last] = [song.from, song.from + song.length].map((at) => beatAt(song.grid, at));
  const from = Math.ceil(first / every);
  const marks = Array.from({ length: Math.max(0, Math.floor(last / every) - from + 1) }, (_, k) => timeOfBeat(song.grid, (from + k) * every) - song.from);
  return marks.filter((at) => at < endOf(song) - song.start);
}

export function withTempo(grid: BeatGrid, bpm: number): BeatGrid {
  return { ...grid, bpm: Math.min(TEMPO.max, Math.max(TEMPO.min, bpm)) };
}

/** Twice as many beats (`by` 2), or half of them (0.5); outside of the tempos there are: as it was. */
export function scaled(grid: BeatGrid, by: 2 | 0.5): BeatGrid {
  const bpm = grid.bpm * by;
  if (bpm < TEMPO.min || bpm > TEMPO.max) return grid;
  const pins = grid.pins.map((pin) => ({ ...pin, beat: pin.beat * by })).filter((pin) => Number.isInteger(pin.beat));
  return { ...grid, bpm, pins };
}

/** The first bar begins at `first` (seconds in the file). */
export function withFirstBeat(grid: BeatGrid, first: number): BeatGrid {
  return { ...grid, first };
}
