import type { Animation, AnimationEnd, Band, Curve, Each, Param, ParamValue } from "../../../generated/index.ts";

/** What can be chosen: the value and what its button says. */
export type Options<T> = readonly (readonly [value: T, label: string])[];
export type BeatAnimation = Extract<Animation, { mode: "beat" }>;
export type SoundAnimation = Extract<Animation, { mode: "audio" }>;
/** What moves a value; "fixed": nothing does. */
export type Mode = Animation["mode"] | "fixed";

export const MODES: Options<Mode> = [["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]];
export const BEATS: Options<number> = [[0.25, "1/4"], [0.5, "1/2"], [1, "1"], [2, "2"], [4, "4"], [8, "8"], [16, "16"]];
export const BANDS: Options<Band> = [["bass", "bass"], ["mid", "mid"], ["high", "high"], ["all", "all"]];
const CURVES: Options<Curve> = [
  ["sine", "sine"],
  ["triangle", "triangle"],
  ["square", "on / off"],
  ["up", "ramp up"],
  ["down", "ramp down"],
  ["hit", "hit"],
  ["random", "random value"],
  ["randomCurve", "random curve"],
];

/** The curves a value can follow; a colour also takes any colour. */
export function curvesFor(param: Param): Options<Curve> {
  if (param.kind !== "color") return CURVES;
  return [...CURVES.map(([curve, label]) => [curve, curve === "random" ? "random between" : label] as const), ["randomColor", "any colour"]];
}

/** What of a band moves a value: its level, or each hit. */
export function movesFor(param: Param): Options<Each> {
  const isColor = param.kind === "color";
  const moves: Options<Each> = [["level", "with the level"], ["switch", "hit: switch"], ["random", isColor ? "hit: random between" : "hit: random"]];
  return isColor ? [...moves, ["randomColor", "hit: any colour"]] : moves;
}

/** What a value follows, short, for its button. */
export function animationText(animation: Animation): string {
  if (animation.mode === "beat") {
    const curve = animation.curve === "randomColor" ? "any colour" : labelOf(CURVES, animation.curve);
    return `♩ ${curve} · ${labelOf(BEATS, animation.beats)}`;
  }
  const hits = animation.each === "level" ? "" : animation.each === "switch" ? " · switch" : " · random";
  return `≋ ${animation.band}${hits}`;
}

/** `before` in another mode: it keeps its ends. A new one starts from `value`, where the control stands. */
export function inMode(mode: Mode, before: Animation | null, param: Param, value: ParamValue): Animation | null {
  if (mode === "fixed") return null;
  const isColor = param.kind === "color";
  const kept = before ? { from: before.from, to: before.to, soft: before.soft } : { ...startingEnds(param, value), soft: false };
  if (mode === "beat") return { mode, curve: isColor ? "randomColor" : "sine", beats: isColor ? 1 : 4, ...kept };
  return { mode, band: "bass", each: isColor ? "randomColor" : "level", ...kept };
}

/** It jumps from one value to the next (on a beat or a hit), so it can do that hard or soft. */
export function steps(animation: Animation): boolean {
  if (animation.mode === "audio") return animation.each !== "level";
  return animation.curve === "random" || animation.curve === "randomColor";
}

/** It moves between its two ends; any colour has none. */
export function hasEnds(animation: Animation): boolean {
  return (animation.mode === "beat" ? animation.curve : animation.each) !== "randomColor";
}

/** From where the value stands to the farther end of its range; a colour to its opposite. */
export function startingEnds(param: Param, value: ParamValue): { from: AnimationEnd; to: AnimationEnd } {
  if (param.kind === "color") return colorEnds(value);
  const from = Number(value) || 0;
  const range = param.kind === "float" ? param : { min: null, max: null };
  const min = range.min ?? Math.min(0, from);
  const max = range.max ?? (Math.max(from * 2, 0) || 1);
  return { from, to: max - from >= from - min ? max : min };
}

function colorEnds(value: ParamValue): { from: AnimationEnd; to: AnimationEnd } {
  const color = Array.isArray(value) ? value : [];
  const [red, green, blue] = [0, 1, 2].map((k) => color[k] ?? 0);
  const alpha = color[3] ?? 1;
  return { from: [red, green, blue, alpha], to: [1 - red, 1 - green, 1 - blue, alpha] };
}

function labelOf<T>(options: Options<T>, value: T): string {
  return options.find(([each]) => each === value)?.[1] ?? String(value);
}
