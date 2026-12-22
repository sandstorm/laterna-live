import { QUARTER_TURN_UNITS } from "../../../core/speed-editor/speed-editor.ts";

/** How the wheel's steps become the playhead's (JOG, SCRL) and an edit's: to be tuned on the device. A full turn is about 45 steps. */
export const GEAR = {
  /** turned slower than this (steps a second) a step is one step: a frame, a beat */
  accelerateFrom: 10,
  /** the most steps one step of the wheel makes when it is turned fast */
  most: 8,
  /** how steeply it gets faster (the gain grows as the speed to this power) */
  steepness: 1.5,
  /** turned slower than this (steps a second) it is slow: with SNAP the playhead holds at edits */
  slowBelow: 6,
  /** a turn after a pause this long (s) starts slow */
  pause: 0.3,
};

/** SHTL: the wheel's angle from where it stood when SHTL was chosen sets the speed (times as fast as playing). */
export const SHUTTLE = {
  /** closer to the middle than this (degrees) it stands still */
  deadDegrees: 3,
  /** at this angle (degrees) it plays at the speed of playing */
  normalAt: 35,
  /** every this many degrees more it goes twice as fast (less: half); the wheel says at most 90° */
  doublingDegrees: 9,
  slowest: 0.25,
  fastest: 64,
};

/** How fast the wheel turns: steps a second, as last measured, and when (ms). */
export interface Pace {
  readonly stepsPerSecond: number;
  readonly at: number;
}

/** The pace after `steps` came at `at` (ms). Reports come in bursts: the pace follows them smoothed. */
export function paced(pace: Pace | null, steps: number, at: number): Pace {
  const seconds = pace ? (at - pace.at) / 1000 : Infinity;
  if (!pace || seconds >= GEAR.pause) return { stepsPerSecond: Math.abs(steps) / GEAR.pause, at };
  const now = Math.abs(steps) / Math.max(seconds, 0.015);
  return { stepsPerSecond: (now + pace.stepsPerSecond) / 2, at };
}

/** How many steps one step of the wheel makes at `pace`: 1 when slow, more when fast (up to `GEAR.most`). */
export function gain(pace: Pace | null): number {
  const rate = pace?.stepsPerSecond ?? 0;
  return Math.max(1, Math.min(GEAR.most, (rate / GEAR.accelerateFrom) ** GEAR.steepness));
}

export function isSlow(pace: Pace | null): boolean {
  return (pace?.stepsPerSecond ?? 0) < GEAR.slowBelow;
}

/** The speed of SHTL with the wheel at `position` (the device's absolute units): ¼× just off the middle, 1× at 35°, twice as fast
 *  every 9° more, at most 64× (near 90°); back: negative. */
export function shuttleSpeed(position: number): number {
  const degrees = (Math.abs(position) / QUARTER_TURN_UNITS) * 90;
  if (degrees < SHUTTLE.deadDegrees) return 0;
  const speed = 2 ** ((degrees - SHUTTLE.normalAt) / SHUTTLE.doublingDegrees);
  return Math.sign(position) * Math.max(SHUTTLE.slowest, Math.min(SHUTTLE.fastest, speed));
}
