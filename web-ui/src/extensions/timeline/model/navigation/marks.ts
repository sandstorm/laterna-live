import type { Song } from "../../../../generated/index.ts";
import { beatAt, timeOfBeat } from "../songs/beats.ts";
import { endOf } from "../tracks/room.ts";

/** Two marks this close (seconds) are one. */
const SAME = 0.001;

/** Where the playhead goes `count` marks on from `time` (back: negative); past the last mark it stays at it. */
export function stepThrough(marks: readonly number[], time: number, count: number): number {
  const sorted = [...new Set(marks)].sort((a, b) => a - b);
  if (count > 0) {
    const ahead = sorted.filter((mark) => mark > time + SAME);
    return ahead[Math.min(count, ahead.length) - 1] ?? time;
  }
  const behind = sorted.filter((mark) => mark < time - SAME).reverse();
  return behind[Math.min(-count, behind.length) - 1] ?? time;
}

/** The song's beats (`every` 1) or bars (4) around `time`, `reach` of them each way, as moments of the timeline (only those in the
 *  song). */
export function beatsAround(song: Song, time: number, every: number, reach: number): number[] {
  const inFile = (at: number) => at - song.start + song.from;
  const here = Math.floor(beatAt(song.grid, inFile(time)) / every);
  const numbers = Array.from({ length: 2 * reach + 3 }, (_, k) => (here - reach - 1 + k) * every);
  return numbers.map((beat) => timeOfBeat(song.grid, beat) - song.from + song.start).filter((at) => at >= song.start - SAME && at <= endOf(song) + SAME);
}

/** The first of `stops` that a move of `seconds` from `time` passes (or lands on); null: none. */
export function stopOnTheWay(stops: readonly number[], time: number, seconds: number): number | null {
  const [from, to] = seconds > 0 ? [time + SAME, time + seconds] : [time + seconds, time - SAME];
  const passed = stops.filter((stop) => stop >= from && stop <= to).sort((a, b) => a - b);
  return (seconds > 0 ? passed[0] : passed.at(-1)) ?? null;
}
