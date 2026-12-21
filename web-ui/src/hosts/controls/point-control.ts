import type { ParamOf } from "../../core/params/params.ts";
import { clamp01, formatValue } from "../../core/values/values.ts";
import { html } from "../dom/dom.ts";
import { controlBox, valueText } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";

type Point = [number, number];

/** A point: a pad in the picture's shape, x to the right, y up (as in a shader). Drag the dot; a double tap puts it back. */
export function pointControl(param: ParamOf<"point">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const text = valueText();
  const { pad, show } = padOf(target.size);
  const { min, max } = rangeOf(param, target.size);
  let held = false;
  const write = (point: Point) => {
    show(clamp01((point[0] - min[0]) / (max[0] - min[0])), clamp01((point[1] - min[1]) / (max[1] - min[1])));
    text.textContent = point.map(formatValue).join(", ");
  };
  const set = (point: Point) => {
    write(point);
    target.set(param, point);
  };
  const moveTo = (event: PointerEvent) => {
    const at = pad.getBoundingClientRect();
    const x = clamp01((event.clientX - at.left) / at.width);
    const y = clamp01(1 - (event.clientY - at.top) / at.height);
    set([min[0] + x * (max[0] - min[0]), min[1] + y * (max[1] - min[1])]);
  };
  const hold = (on: boolean) => {
    held = on;
    target.hold?.(param, on);
  };
  pad.onpointerdown = (event) => {
    if (target.isMoved(param)) return;
    pad.setPointerCapture(event.pointerId);
    hold(true);
    moveTo(event);
  };
  pad.onpointermove = (event) => {
    if (held) moveTo(event);
  };
  pad.onpointerup = pad.onpointercancel = () => {
    if (held) hold(false);
  };
  pad.ondblclick = () => {
    if (!target.isMoved(param)) set([...(param.default as Point)]);
  };
  const sync = () => {
    const value = target.valueOf(param);
    if (!held && Array.isArray(value)) write([Number(value[0]) || 0, Number(value[1]) || 0]);
  };
  return { element: controlBox(param, pad, { value: text, extras, more: "control--wide" }), param, fader: null, sync };
}

/** The pad with its cross and dot; `show` puts them at `x`, `y` (0..1, up is more). */
function padOf(size: readonly [number, number]): { pad: HTMLElement; show: (x: number, y: number) => void } {
  const horizontal = html`<i class="pad__line pad__line--horizontal"></i>`;
  const vertical = html`<i class="pad__line pad__line--vertical"></i>`;
  const dot = html`<i class="pad__dot"></i>`;
  const pad = html`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}>${horizontal}${vertical}${dot}</div>`;
  const show = (x: number, y: number) => {
    dot.style.left = vertical.style.left = `${x * 100}%`;
    dot.style.top = horizontal.style.top = `${(1 - y) * 100}%`;
  };
  return { pad, show };
}

/** A point's range: its own, else 0..1, or the picture's size for one in pixels (an ISF point2D without MIN / MAX). */
function rangeOf(param: ParamOf<"point">, size: readonly [number, number]): { min: Point; max: Point } {
  const { min, max } = param;
  if (min && max && max[0] > min[0] && max[1] > min[1]) return { min, max };
  const defaults = Array.isArray(param.default) ? param.default : [];
  const inPixels = defaults.some((value) => Math.abs(Number(value)) > 1);
  return { min: [0, 0], max: inPixels ? [size[0], size[1]] : [1, 1] };
}
