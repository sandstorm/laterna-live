import type { Keyframe, Param } from "../../../generated/index.ts";
import { toHex } from "../../../core/values/values.ts";
import { classes, html, svg } from "../../../hosts/dom/dom.ts";
import { jumps, waypoints } from "../model/values/keyframes.ts";
import type { Range } from "../model/values/ranges.ts";
import { textOf } from "./value-text.ts";

/** The height of what is drawn in a lane, and of the edge that a curve leaves free (px, as in value-lanes.css). */
export const HEIGHT = 42;
export const EDGE = 5;

/** What is drawn: a value's way through its clip of `length` seconds, `width` pixels wide. */
export interface Way {
  readonly keyframes: readonly Keyframe[];
  readonly length: number;
  readonly width: number;
}

/** Where a number is in its lane (px from the top). */
export function heightOf(value: number, { min, max }: Range): number {
  return HEIGHT - EDGE - ((value - min) / (max - min)) * (HEIGHT - 2 * EDGE);
}

/** A number's way as a line. */
export function curve({ keyframes, length, width, range }: Way & { range: Range }): SVGElement {
  const points = waypoints(keyframes, length).map(({ at, value }) => `${((at / length) * width).toFixed(1)},${heightOf(Number(value), range).toFixed(1)}`);
  return svg`<svg class="value-lane__curve" viewBox=${`0 0 ${width.toFixed(1)} ${HEIGHT}`} preserveAspectRatio="none"><polyline points=${points.join(" ")} /></svg>`;
}

/** A colour's way as a band in these colours; anything else as a piece from each keyframe to the next, with the value on it. */
export function bandOf(param: Param, way: Way): HTMLElement[] {
  if (param.kind === "color") return [html`<i class="value-lane__band" style=${{ background: gradient(way) }}></i>`];
  const { keyframes, length } = way;
  return keyframes.flatMap((keyframe, k) => {
    const from = k === 0 ? 0 : Math.max(0, keyframe.at);
    const to = Math.min(length, keyframes[k + 1]?.at ?? length);
    if (to <= from) return [];
    const look = classes("value-lane__piece", param.kind === "bool" && keyframe.value === true && "value-lane__piece--on", jumps(param) && "value-lane__piece--jumps");
    const place = { left: `${(from / length) * 100}%`, width: `${((to - from) / length) * 100}%`, paddingLeft: k === 0 && keyframe.at > 0 ? `calc(${((keyframe.at / length) * way.width).toFixed(1)}px + 12px)` : "12px" };
    return [html`<span class=${look} style=${place}>${textOf(param, keyframe.value)}</span>`];
  });
}

function gradient({ keyframes, length }: Way): string {
  const stops = waypoints(keyframes, length).map(({ at, value }) => `${toHex(value as number[])} ${((at / length) * 100).toFixed(2)}%`);
  return `linear-gradient(to right, ${stops.join(", ")})`;
}
