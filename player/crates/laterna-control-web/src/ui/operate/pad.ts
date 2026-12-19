// A point control in the SEL strip: a pad in the ME's aspect.
import { html } from "../common.ts";
import type { ParamOf } from "./controls.ts";
import { state } from "./link.ts";
import { formatValue } from "./widgets.ts";
import { startEditing, doneEditing, type Parts } from "./controls.ts";

/** The ME's size (the active one's), or `fallback`. */
function meSize(fallback: [number, number]): [number, number] {
  return state?.mes?.[state.active]?.size ?? fallback;
}

/** A point's range: its own, else 0..1, or 0..the ME's size for one in pixels (an ISF point2D without MIN / MAX). */
function pointRange(p: ParamOf<"point">): { min: [number, number]; max: [number, number] } {
  if (Array.isArray(p.min) && Array.isArray(p.max) && p.max[0] > p.min[0] && p.max[1] > p.min[1]) return { min: p.min, max: p.max };
  const defaults: number[] = Array.isArray(p.default) ? p.default : [];
  const inPixels = defaults.some((v) => Math.abs(v) > 1);
  return { min: [0, 0], max: inPixels ? meSize([1920, 1080]) : [1, 1] };
}

/** A point: a pad in the ME's aspect, x to the right, y up (as in a shader); drag the dot, double-tap for the
 *  default. */
export function pointControl(p: ParamOf<"point">, { box, value, send }: Parts): void {
  const range = pointRange(p);
  const size = meSize([16, 9]);
  const pad = html`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}><div class="hx"></div><div class="hy"></div><div class="dot"></div></div>`;
  const [horizontal, vertical, dot] = pad.children as unknown as HTMLElement[];
  let point: [number, number] = [0, 0];
  const fraction = (v: number, k: number) => (v - range.min[k]) / (range.max[k] - range.min[k]);
  const clamp = (x: number) => Math.max(0, Math.min(1, x));
  const show = () => {
    const left = clamp(fraction(point[0], 0)) * 100 + "%";
    const top = (1 - clamp(fraction(point[1], 1))) * 100 + "%";
    dot.style.left = vertical.style.left = left;
    dot.style.top = horizontal.style.top = top;
    value.textContent = point.map(formatValue).join(", ");
  };
  const moveTo = (ev: PointerEvent) => {
    const r = pad.getBoundingClientRect();
    const fx = clamp((ev.clientX - r.left) / r.width);
    const fy = clamp(1 - (ev.clientY - r.top) / r.height);
    point = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
    show();
    send(point);
  };
  const done = () => doneEditing(p.name);
  pad.addEventListener("pointerdown", (ev) => {
    startEditing(p.name);
    pad.setPointerCapture(ev.pointerId);
    moveTo(ev);
  });
  pad.addEventListener("pointermove", (ev) => {
    if (pad.hasPointerCapture(ev.pointerId)) moveTo(ev);
  });
  pad.addEventListener("pointerup", done);
  pad.addEventListener("pointercancel", done);
  pad.addEventListener("dblclick", () => {
    point = [...(p.default as [number, number])];
    show();
    send(point);
  });
  box.append(pad);
  box.sync = (v) => {
    if (!Array.isArray(v)) return;
    point = [Number(v[0]) || 0, Number(v[1]) || 0];
    show();
  };
}
