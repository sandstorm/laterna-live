import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { Me, Route } from "../../../generated/index.ts";
import { pairedDifferences, type Window } from "./pairs.ts";
import { robust } from "./robust.ts";
import { clapTimes, flashTimes, type CameraFrame } from "./video-events.ts";

/** The flashes of a delay test, a second apart, the first a second after it is asked for (DELAY_TEST_FLASHES in laterna-core, api/command/output.rs). */
export const FLASHES = 8;
/** How long the page listens and looks after it asked for them (ms). */
export const FLASHES_LAST_MS = (FLASHES + 1.5) * 1000;
export const CLAPS = 5;
/** How long a calibration listens and looks (ms). */
export const CLAPS_LAST_MS = 9000;

/** The delays SoundOutputs takes (ms; sound_outputs.rs). */
const DELAY = { least: -500, most: 1000 };
/** A camera's picture is usually 30–100 ms behind its sound in the browser; a clap's picture is after its sound. */
const CLAP_WINDOW: Window = { least: -50, most: 300, likely: 60 };
/** Flashes are a second apart: a click within 450 ms of one is its. */
const FLASH_REACH = 450;
/** Values within this of each other (ms) are never outliers: a camera's frame is 17–33 ms. */
const TOLERANCE = 8;

/** Why nothing came out. */
export interface Failed {
  readonly failed: string;
}

/** How much later this camera's picture comes than the microphone's sound, in the page (ms). */
export interface CameraLateness {
  readonly late: number;
  readonly spread: number;
  readonly claps: number;
}

/** What a delay test found. */
export interface Measurement {
  /** how much earlier the click is heard than its flash is seen (ms; below 0: later) */
  readonly soundEarly: number;
  readonly spread: number;
  readonly flashes: number;
  /** the delay that makes them meet (ms) */
  readonly delay: number;
}

/** The claps' picture against their sound: how late this camera is. */
export function calibrated(frames: readonly CameraFrame[], onsets: readonly number[]): CameraLateness | Failed {
  const differences = pairedDifferences(clapTimes(frames), onsets, CLAP_WINDOW);
  const late = robust(differences, TOLERANCE);
  if (!late || late.count < 3) return { failed: `${late?.count ?? 0} claps seen and heard: clap again.` };
  return { late: late.value, spread: late.spread, claps: late.count };
}

/**
 * The flashes seen against the clicks heard, less how late the camera is: how early the sound is. The click is planned for the
 * flash's frame and heard `delay` after it, so a sound early by `e` meets its picture with a delay of `delay + e`.
 */
export function measured(frames: readonly CameraFrame[], onsets: readonly number[], test: { camera: CameraLateness; delay: number; flashMs: number }): Measurement | Failed {
  const late = test.camera.late;
  const window = { least: late - FLASH_REACH, most: late + FLASH_REACH, likely: late };
  const early = robust(pairedDifferences(flashTimes(frames, test.flashMs), onsets, window), TOLERANCE);
  if (!early || early.count < FLASHES / 2) return { failed: `${early?.count ?? 0} of ${FLASHES} flashes seen and heard: is the camera on the wall?` };
  const soundEarly = early.value - late;
  const delay = Math.min(Math.max(Math.round(test.delay + soundEarly), DELAY.least), DELAY.most);
  return { soundEarly, spread: Math.hypot(early.spread, test.camera.spread), flashes: early.count, delay };
}

/** "Sound 42 ms early · ±6 ms · 8 flashes" */
export function resultLine({ soundEarly, spread, flashes }: Measurement): string {
  const ms = Math.round(Math.abs(soundEarly));
  const how = ms === 0 ? "Sound on time" : `Sound ${ms} ms ${soundEarly > 0 ? "early" : "late"}`;
  return `${how} · ±${Math.round(spread)} ms · ${flashes} flashes`;
}

/** "Camera 64 ms late · ±5 ms · 5 claps" */
export function cameraLine({ late, spread, claps }: CameraLateness): string {
  return `Camera ${Math.round(late)} ms late · ±${Math.round(spread)} ms · ${claps} claps`;
}

/** Where a camera's lateness is kept on this device: by its name and the clock its frames are timed by. */
export function calibrationKey(camera: string, timing: string): string {
  return `laterna.delay-measure.camera:${camera}:${timing}`;
}

export function readCalibration(kept: string | null): CameraLateness | null {
  try {
    const value = kept ? JSON.parse(kept) : null;
    return value && [value.late, value.spread, value.claps].every(Number.isFinite) ? value : null;
  } catch {
    return null;
  }
}

/** An output the flashes can be on: a route that is open. */
export interface OutputChoice {
  readonly route: Route;
  readonly label: string;
}

export function outputChoices(routes: readonly Route[]): OutputChoice[] {
  return routes.filter((route) => route.open !== false).map((route) => ({ route, label: label(route) }));
}

function label(route: Route): string {
  const sink = route.decklink ?? route.syphon ?? (route.window ? `Window ${route.window.id}` : "output");
  const shows = route.multiview ? "multiview" : `${route.me} ${route.feed}`;
  return `${route.name ?? sink} · ${shows}`;
}

/** Asked before the flashes: who sees them and hears the clicks. */
export function flashInterruption({ route, label }: OutputChoice, mes: readonly Me[]): Interruption {
  const me = mes.find(({ name }) => name === route.me);
  const onAir = me && !route.multiview && isSeen(me) ? [me.name] : [];
  return {
    question: "Flash this output?",
    effects: [`${FLASHES} white frames on ${label}, a second apart, over all it shows.`, "A click on the PA with each."],
    onAir,
    confirm: "flash",
  };
}

function isSeen(me: Me): boolean {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}
