import { median } from "./robust.ts";

/** What the microphone recorded: one channel from `start` (seconds of the clock its samples are counted on). */
export interface SoundRecording {
  readonly samples: Float32Array;
  /** samples a second */
  readonly rate: number;
  readonly start: number;
}

/** The loudest sample of each stretch this long (s) says how loud the room is. */
const WINDOW = 0.002;
/** An onset needs this much quiet before it (s): a sound that goes on is none. */
const QUIET_BEFORE = 0.02;
/** After an onset, what follows this long (s) belongs to it: its echo, a hand clapping twice, a click heard twice. */
const BELONGS = 0.25;
/** The threshold, times the room's level (the median of the stretches' loudest samples), and at least this. */
const ABOVE_ROOM = 8;
const LEAST = 0.01;
/** Its beginning: back from where it crosses the threshold while it is above this part of the threshold, at most 1 ms. */
const RISE = 0.25;
const RISE_MOST = 0.001;

/**
 * When sharp sounds begin (claps, the test's clicks), in seconds of the recording's clock.
 *
 * A sound counts where a sample is louder than 8 times the room (and than 0.01) after 20 ms below that; its beginning is
 * then looked for back along its rise, to the sample. What follows it for 250 ms is its own (the echo of a hall, a double click).
 */
export function audioOnsets({ samples, rate, start }: SoundRecording): number[] {
  const window = Math.max(1, Math.round(WINDOW * rate));
  const loudest = windowPeaks(samples, window);
  const threshold = Math.max(ABOVE_ROOM * median(loudest), LEAST);
  const quiet = Math.ceil((QUIET_BEFORE * rate) / window);
  const onsets: number[] = [];
  let free = 0;
  for (let i = 0; i < samples.length; i++) {
    if (i < free || Math.abs(samples[i]) <= threshold || !quietBefore(loudest.slice(Math.max(0, Math.floor(i / window) - quiet), Math.floor(i / window)), threshold)) continue;
    onsets.push(start + riseStart(samples, i, threshold * RISE, Math.round(RISE_MOST * rate)) / rate);
    free = i + Math.round(BELONGS * rate);
  }
  return onsets;
}

/** The loudest sample of each stretch of `window`. */
function windowPeaks(samples: Float32Array, window: number): number[] {
  const peaks: number[] = [];
  for (let from = 0; from < samples.length; from += window) {
    let peak = 0;
    for (let i = from; i < Math.min(from + window, samples.length); i++) peak = Math.max(peak, Math.abs(samples[i]));
    peaks.push(peak);
  }
  return peaks;
}

/** The stretches before (as many as there are at the recording's start) are below `threshold`. */
function quietBefore(before: readonly number[], threshold: number): boolean {
  return before.every((peak) => peak <= threshold);
}

/** Back from `i` while the samples are above `level`, at most `most` samples. */
function riseStart(samples: Float32Array, i: number, level: number, most: number): number {
  let at = i;
  while (at > 0 && i - at < most && Math.abs(samples[at - 1]) > level) at--;
  return at;
}

/** A piece of what the microphone sent: from the sound clock's frame `frame` on. */
export interface SoundChunk {
  readonly frame: number;
  readonly samples: Float32Array;
}

/** The pieces in one recording, each at its frame (a gap is silence, what overlaps the one before is left out). */
export function joined(chunks: readonly SoundChunk[], rate: number): SoundRecording {
  const first = chunks[0]?.frame ?? 0;
  const end = chunks.reduce((most, { frame, samples }) => Math.max(most, frame + samples.length), first);
  const samples = new Float32Array(end - first);
  let filled = 0;
  for (const chunk of chunks) {
    const at = Math.max(chunk.frame - first, filled);
    samples.set(chunk.samples.subarray(at - (chunk.frame - first)), at);
    filled = Math.max(filled, chunk.frame - first + chunk.samples.length);
  }
  return { samples, rate, start: first / rate };
}
