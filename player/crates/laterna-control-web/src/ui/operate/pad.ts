// A point control in the SEL strip: a pad in the ME's aspect.
import { html } from "../common.ts";
import { state } from "./link.ts";
import { formatValue } from "./widgets.ts";
import { startEditing, doneEditing } from "./editing.ts";
import { asControl, type Control, type ParamOf, type Send } from "./controls.ts";

type Point = [number, number];

/** The ME's size (the active one's), or `fallback`. */
function meSize(fallback: Point): Point {
  return state?.mes?.[state.activeMe]?.size ?? fallback;
}

/** A point's range: its own, else 0..1, or 0..the ME's size for one in pixels (an ISF point2D without MIN / MAX). */
function pointRange(param: ParamOf<"point">): { min: Point; max: Point } {
  const { min, max } = param;
  if (Array.isArray(min) && Array.isArray(max) && max[0] > min[0] && max[1] > min[1]) return { min, max };
  const defaults: number[] = Array.isArray(param.default) ? param.default : [];
  const inPixels = defaults.some((v) => Math.abs(v) > 1);
  return { min: [0, 0], max: inPixels ? meSize([1920, 1080]) : [1, 1] };
}

/** A point: a pad in the ME's aspect, x to the right, y up (as in a shader); drag the dot, double-tap for the
 *  default. */
export function pointControl(param: ParamOf<"point">, send: Send): Control {
  const range = pointRange(param);
  const size = meSize([16, 9]);
  let point: Point = [0, 0];
  const fraction = (v: number, k: number) => (v - range.min[k]) / (range.max[k] - range.min[k]);
  const clamp = (x: number) => Math.max(0, Math.min(1, x));
  const show = () => {
    const left = clamp(fraction(point[0], 0)) * 100 + "%";
    const top = (1 - clamp(fraction(point[1], 1))) * 100 + "%";
    dot.style.left = vertical.style.left = left;
    dot.style.top = horizontal.style.top = top;
    valueText.textContent = point.map(formatValue).join(", ");
  };
  /** the point where the pointer is: shown and sent */
  const moveTo = (ev: PointerEvent) => {
    const r = pad.getBoundingClientRect();
    const fx = clamp((ev.clientX - r.left) / r.width);
    const fy = clamp(1 - (ev.clientY - r.top) / r.height);
    point = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
    show();
    send(point);
  };
  /** touched: held, and the point moves there */
  const grab = (ev: PointerEvent) => {
    startEditing(param.name);
    pad.setPointerCapture(ev.pointerId);
    moveTo(ev);
  };
  /** dragged */
  const drag = (ev: PointerEvent) => {
    if (pad.hasPointerCapture(ev.pointerId)) moveTo(ev);
  };
  /** let go */
  const letGo = () => doneEditing(param.name);
  /** double-tapped: back to the default */
  const reset = () => {
    point = [...(param.default as Point)];
    show();
    send(point);
  };
  const horizontal = html`<div class="hx"></div>`;
  const vertical = html`<div class="hy"></div>`;
  const dot = html`<div class="dot"></div>`;
  const pad = html`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }} onpointerdown=${grab} onpointermove=${drag} onpointerup=${letGo} onpointercancel=${letGo} ondblclick=${reset}>
    ${horizontal}${vertical}${dot}
  </div>`;
  const valueText = html`<span></span>`;
  const box = html`<div class="ctrl other point" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}</div>
    ${pad}
  </div>`;
  return asControl(box, (value) => {
    if (!Array.isArray(value)) return;
    point = [Number(value[0]) || 0, Number(value[1]) || 0];
    show();
  });
}
