import { madSigma, median } from "./robust.ts";

/** A camera's frame as it is measured: when it was taken (ms) and the mean brightness (0..255) of each cell of a grid over it. */
export interface CameraFrame {
  readonly time: number;
  readonly cells: readonly number[];
}

/** A cell's brightness before a frame: the median of this many frames before it. */
const BEFORE = 4;
/** A flash may be on a small part of the picture (a wall far away): the cells that rose most, this part of them, say how much. */
const TOP_PART = 0.05;
/** An event: this many standard deviations of the signal above its median (but half the strongest is enough: a room where much moves
 *  a little), and at least this (brightness 0..255). */
const SIGMAS = 8;
const LEAST_RISE = 10;
const LEAST_MOTION = 2;
/** Frames above the threshold this close (ms) are one event. */
const ONE_EVENT = 300;

/**
 * When the flashes begin, in the frames' time (ms).
 *
 * Per frame, how much the brightest-rising cells rose above their brightness in the frames before. A flash is a run of frames that
 * rose clearly; its moment is the centre of its rises over that run and the frames beside it, weighted by them: a flash the camera
 * saw half in one frame and half in the next is between them (the camera's frames last 17–33 ms, a flash one frame of the show).
 * Half the show's frame (`flashMs`) before that centre it began.
 */
export function flashTimes(frames: readonly CameraFrame[], flashMs: number): number[] {
  const rises = frames.map((_, i) => (i < BEFORE ? 0 : rise(frames, i)));
  const runs = eventRuns(frames, rises, LEAST_RISE);
  return runs.map(({ from, to }) => centre(frames, rises, from - 1, to + 1) - flashMs / 2);
}

/**
 * When the claps are, in the frames' time (ms).
 *
 * Per frame, how much the picture moved since the one before (the mean change of its cells): a clap is a run of motion. Its moment
 * is where the hands stop: per frame, how far the picture is from where it was before the run, which grows while the hands close and
 * stays once they met. The steepest step of that growth, drawn on as a line, reaches where it stays at the moment they met, as
 * the camera saw it. (Its frames mix what happened during them: a flash's centre, `flashTimes`, is in its frames' time the same
 * way, so the camera's lateness measured with claps holds for flashes.)
 */
export function clapTimes(frames: readonly CameraFrame[]): number[] {
  const motion = frames.map((frame, i) => (i ? moved(frames[i - 1], frame) : 0));
  return eventRuns(frames, motion, LEAST_MOTION).map(({ from, to }) => met(frames, Math.max(0, from - 2), to));
}

/** How much the cells that rose most rose above their brightness before frame `i`. */
function rise(frames: readonly CameraFrame[], i: number): number {
  const { cells } = frames[i];
  const rises = cells.map((cell, c) => cell - median(frames.slice(i - BEFORE, i).map((frame) => frame.cells[c])));
  const top = rises.sort((a, b) => b - a).slice(0, Math.max(1, Math.round(cells.length * TOP_PART)));
  return top.reduce((sum, each) => sum + each, 0) / top.length;
}

function moved(before: CameraFrame, frame: CameraFrame): number {
  return frame.cells.reduce((sum, cell, c) => sum + Math.abs(cell - before.cells[c]), 0) / frame.cells.length;
}

/** The runs of frames whose `signal` is well above its usual level (and above `least`); runs close together are one. */
function eventRuns(frames: readonly CameraFrame[], signal: readonly number[], least: number): { from: number; to: number }[] {
  const threshold = Math.max(Math.min(median(signal) + SIGMAS * madSigma(signal), Math.max(...signal) / 2), least);
  const runs: { from: number; to: number }[] = [];
  signal.forEach((value, i) => {
    if (value <= threshold) return;
    const last = runs.at(-1);
    if (last && frames[i].time - frames[last.to].time < ONE_EVENT) last.to = i;
    else runs.push({ from: i, to: i });
  });
  return runs;
}

/** The time of frames `from`..`to` (those there are), weighted by how much they rose. */
function centre(frames: readonly CameraFrame[], rises: readonly number[], from: number, to: number): number {
  let [sum, weights] = [0, 0];
  for (let i = Math.max(0, from); i <= Math.min(to, frames.length - 1); i++) {
    const weight = Math.max(0, rises[i]);
    sum += weight * frames[i].time;
    weights += weight;
  }
  return sum / weights;
}

/** Where the line through the steepest step away from frame `base` (up to frame `to` and two after it) reaches the farthest. */
function met(frames: readonly CameraFrame[], base: number, to: number): number {
  const last = Math.min(to + 2, frames.length - 1);
  const away = frames.slice(base, last + 1).map((frame) => moved(frames[base], frame));
  const farthest = Math.max(...away);
  let steepest = 1;
  for (let k = 2; k < away.length; k++) if (away[k] - away[k - 1] > away[steepest] - away[steepest - 1]) steepest = k;
  const [at, before] = [frames[base + steepest].time, frames[base + steepest - 1].time];
  const slope = (away[steepest] - away[steepest - 1]) / (at - before);
  return at + (farthest - away[steepest]) / slope;
}
