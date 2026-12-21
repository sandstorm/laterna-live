import { html } from "../../../hosts/dom/dom.ts";
import { timeText } from "../model/transport/time-text.ts";

/** How far apart the marks are at least (px), and the seconds they may be apart. */
const APART = 56;
const STEPS = [1, 2, 5, 10, 20, 30, 60];

/** The time over the tracks. */
export function ruler(seconds: number, pixelsPerSecond: number): HTMLElement {
  const every = STEPS.find((step) => step * pixelsPerSecond >= APART) ?? 120;
  const marks = Array.from({ length: Math.ceil(seconds / every) }, (_, k) => k * every);
  return html`<div class="tracks__ruler">
    ${marks.map((time) => html`<span class="tracks__time" style=${{ left: `${(time * pixelsPerSecond).toFixed(1)}px` }}>${timeText(time).replace(/\.0$/, "")}</span>`)}
  </div>`;
}
