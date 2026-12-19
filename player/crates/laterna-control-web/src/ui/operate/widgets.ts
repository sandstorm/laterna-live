// Inputs Operate builds its panels from (slider, fader, name field) and how values are written.
import { html } from "../common.ts";

export function percent(x: number): string {
  return `${Math.round(x * 100)} %`;
}
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

/** A colour [r, g, b, a] (0..1) as #rrggbb. */
export function toHex(color: number[] | null | undefined): string {
  const channel = (k: number) =>
    Math.round(clamp01(color?.[k] ?? 0) * 255)
      .toString(16)
      .padStart(2, "0");
  return "#" + channel(0) + channel(1) + channel(2);
}
/** a colour, r, g, b, a: 0..1 each */
export type Color = [number, number, number, number];

/** #rrggbb as a colour [r, g, b, a] with alpha `alpha`. */
export function fromHex(hex: string, alpha?: number): Color {
  const channel = (at: number) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(1), channel(3), channel(5), alpha ?? 1];
}
/** A value with as many decimals as it needs to show (2 below 10, 1 below 100). */
export function formatValue(v: number): string {
  if (Math.abs(v) >= 100) return v.toFixed(0);
  if (Math.abs(v) >= 10) return v.toFixed(1);
  return v.toFixed(2);
}

/** Paints the blue part of a slider, after its value was set. */
export function fillTrack(input: EventTarget | null): void {
  if (!(input instanceof HTMLInputElement) || input.type !== "range") return;
  const min = Number(input.min);
  const max = Number(input.max);
  const filled = Math.max(0, Math.min(1, (Number(input.value) - min) / (max - min))) || 0;
  input.style.setProperty("--p", String(filled));
}
// (dragged: whichever it is)
document.addEventListener("input", (ev) => fillTrack(ev.target), true);

/** A slider (when the range is known) or a number field. */
export function numberInput(min: number | null, max: number | null, value: number, onValue: (v: number) => void): HTMLInputElement {
  const slides = min !== null && max !== null && max > min;
  const input = slides
    ? html<HTMLInputElement>`<input type="range" min=${min} max=${max} step=${(max - min) / 1000}>`
    : html<HTMLInputElement>`<input type="number" step="any">`;
  input.value = String(value);
  fillTrack(input);
  input.oninput = () => {
    const v = parseFloat(input.value);
    if (Number.isFinite(v)) onValue(v);
  };
  return input;
}

/** a vertical fader; `show(value)` puts it where a value from the show is */
export type Fader = HTMLDivElement & { show(value: number): void };

/** A vertical fader from `min` to `max`, up is more. `onValue` while it is dragged; `onHold(true)` when it is
 *  touched, `onHold(false)` when let go. */
export function fader(min: number, max: number, value: number, onValue: (v: number) => void, onHold: (held: boolean) => void = () => {}): Fader {
  const f = html<HTMLDivElement>`<div class="vf" tabindex="0" role="slider"><i class="fill"></i><i class="hw" hidden></i><i class="cap"></i></div>` as Fader;
  /** where it is, 0..1 */
  let position = 0;
  /** where the drag began */
  let dragFrom: { y: number; position: number } | null = null;
  const disabled = () => f.classList.contains("off");
  f.show = (v) => {
    position = clamp01((v - min) / (max - min)) || 0;
    f.style.setProperty("--p", String(position));
  };
  const moveTo = (to: number) => {
    f.show(min + clamp01(to) * (max - min));
    onValue(min + position * (max - min));
  };
  f.onpointerdown = (ev) => {
    if (disabled()) return;
    f.setPointerCapture(ev.pointerId);
    dragFrom = { y: ev.clientY, position };
    onHold(true);
  };
  f.onpointermove = (ev) => {
    // (the cap is 24 px high: it goes the fader's height less that)
    if (dragFrom && ev.clientY !== dragFrom.y) moveTo(dragFrom.position + (dragFrom.y - ev.clientY) / (f.clientHeight - 24));
  };
  f.onpointerup = f.onpointercancel = () => {
    if (!dragFrom) return;
    dragFrom = null;
    onHold(false);
  };
  f.onkeydown = (ev) => {
    const step = ev.key === "ArrowUp" ? 0.01 : ev.key === "ArrowDown" ? -0.01 : 0;
    if (!step || disabled()) return;
    ev.preventDefault();
    moveTo(position + step);
  };
  f.show(value);
  return f;
}

/** A field for a name; `usual`: what it is called without one. Saved a moment after it was left, so that the tap that
 *  left it still meets its button. */
export function nameField(cls: string, value: string, usual: string, save: (name: string) => void): HTMLInputElement {
  const input = html<HTMLInputElement>`<input class=${"nm " + cls} type="text" maxlength="60" placeholder=${usual} enterkeyhint="done">`;
  input.value = value;
  input.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") input.blur();
  };
  input.onchange = () => setTimeout(() => save(input.value.trim()), 250);
  return input;
}
