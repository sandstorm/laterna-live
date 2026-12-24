import type { Harmony, Param } from "../../../generated/index.ts";
import type { ParamOf } from "../../../core/params/params.ts";
import { clamp01, type Color } from "../../../core/values/values.ts";

/** A colour on the wheel: its hue (0..1, once around from red), how strong and how bright it is (0..1). */
export interface Hsv {
  readonly hue: number;
  readonly strong: number;
  readonly bright: number;
}

/** How a scene's colours can be connected: the button and what it does. The show does it (laterna-show-types' ColorWheel). */
export const HARMONIES: readonly (readonly [harmony: Harmony | null, label: string, hint: string])[] = [
  [null, "free", "each colour on its own"],
  ["similar", "similar", "neighbours on the wheel"],
  ["monochrome", "one hue", "all in the hue of colA"],
  ["complementary", "opposite", "colB opposite colA"],
  ["splitComplementary", "split", "colB and colC beside the opposite of colA"],
  ["triad", "triad", "a third of the wheel apart"],
];

/** How far from the middle the strongest colours are (of the disc's width). */
const RADIUS = 0.45;

export function hsvOf([red, green, blue]: readonly number[]): Hsv {
  const bright = Math.max(red, green, blue);
  const range = bright - Math.min(red, green, blue);
  if (range < 1e-6) return { hue: 0, strong: 0, bright };
  const sixth = bright === red ? ((green - blue) / range + 6) % 6 : bright === green ? (blue - red) / range + 2 : (red - green) / range + 4;
  return { hue: sixth / 6, strong: range / bright, bright };
}

export function colorOf({ hue, strong, bright }: Hsv, alpha: number): Color {
  const channel = (n: number) => {
    const k = (n + hue * 6) % 6;
    return bright - bright * strong * clamp01(Math.min(k, 4 - k));
  };
  return [channel(5), channel(3), channel(1), alpha];
}

/** `color` as it is shown after `before`: a grey or a black has no hue, and the one it had stays, for the way back. */
export function hsvAfter(before: Hsv, color: readonly number[]): Hsv {
  const next = hsvOf(color);
  return { hue: next.strong ? next.hue : before.hue, strong: next.bright ? next.strong : before.strong, bright: next.bright };
}

/** Where a colour is on the disc (0..1 from its left and its top): red at the top, grey in the middle. */
export function placeOf({ hue, strong }: Hsv): { x: number; y: number } {
  const angle = hue * 2 * Math.PI;
  return { x: 0.5 + RADIUS * strong * Math.sin(angle), y: 0.5 - RADIUS * strong * Math.cos(angle) };
}

/** The colour at a place of the disc, as bright as `before`. (Black gets bright: nothing would show else.) */
export function hsvAt({ x, y }: { x: number; y: number }, before: Hsv): Hsv {
  const [right, up] = [x - 0.5, 0.5 - y];
  const hue = (Math.atan2(right, up) / (2 * Math.PI) + 1) % 1;
  return { hue, strong: Math.min(1, Math.hypot(right, up) / RADIUS), bright: before.bright < 0.02 ? 1 : before.bright };
}

/** A colour typed, with or without #, as #rrggbb; null: it is none. */
export function typedHex(text: string): string | null {
  const hex = text.trim().replace(/^#?/, "#");
  return /^#[0-9a-f]{6}$/i.test(hex) ? hex : null;
}

/** Whether harmonies connect these colours: they do that by role (colA…), and need the main one and another. */
export function canConnect(colors: readonly ParamOf<"color">[]): boolean {
  const roles = colors.filter(({ label }) => /^(colA|colB|colC|colBg)$/.test(label));
  return roles.length > 1 && roles.some(({ label }) => label === "colA");
}

export function isColor(param: Param): param is ParamOf<"color"> {
  return param.kind === "color";
}
