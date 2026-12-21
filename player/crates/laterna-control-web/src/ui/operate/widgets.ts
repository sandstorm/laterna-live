// Inputs Operate builds its panels from (slider, fader, name field) and how values are written.
import { html, classes } from "../common.ts";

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
/** Dark text reads better on the colour than white. */
export function isLight(color: number[]): boolean {
  return 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2] > 0.55;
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

/** A slider (when the range is known) or a number field; `onValue` with each value dragged or typed that is a number. */
export function numberInput(min: number | null, max: number | null, value: number, onValue: (v: number) => void): HTMLInputElement {
  /** a value dragged or typed */
  const changed = (ev: Event) => {
    const typed = parseFloat((ev.target as HTMLInputElement).value);
    if (Number.isFinite(typed)) onValue(typed);
  };
  if (min === null || max === null || max <= min) return html`<input type="number" step="any" value=${value} oninput=${changed}>`;
  const filled = String(clamp01((value - min) / (max - min)) || 0);
  return html`<input type="range" min=${min} max=${max} step=${(max - min) / 1000} value=${value} style=${{ "--p": filled }} oninput=${changed}>`;
}

/** `act` as soon as `button` is pressed, not when it is let go: for what is timed by hand. (By keyboard: with the click,
 *  which then has no pointer.) */
export function onPress(button: HTMLElement, act: () => void): void {
  button.addEventListener("pointerdown", (ev) => {
    if (ev.button === 0) act();
  });
  button.addEventListener("click", (ev) => {
    if (ev.detail === 0) act();
  });
}

/** a vertical fader; `show(value)` puts it where a value from the show is */
export type Fader = HTMLDivElement & { show(value: number): void };

/** A vertical fader from `min` to `max`, up is more. `onValue` while it is dragged; `onHold(true)` when it is
 *  touched, `onHold(false)` when let go. `more`: classes besides "vf" ("off": it does not move; "hue"). */
export function fader(min: number, max: number, value: number, onValue: (v: number) => void, onHold: (held: boolean) => void = () => {}, more: string | false = false): Fader {
  /** where it is, 0..1 */
  let position = 0;
  /** where the drag began */
  let dragFrom: { y: number; position: number } | null = null;
  const disabled = () => element.classList.contains("off");
  const show = (v: number) => {
    position = clamp01((v - min) / (max - min)) || 0;
    element.style.setProperty("--p", String(position));
  };
  const moveTo = (to: number) => {
    show(min + clamp01(to) * (max - min));
    onValue(min + position * (max - min));
  };
  /** touched: the drag begins */
  const grab = (ev: PointerEvent) => {
    if (disabled()) return;
    element.setPointerCapture(ev.pointerId);
    dragFrom = { y: ev.clientY, position };
    onHold(true);
  };
  /** dragged: up is more (the cap is 24 px high: it goes the fader's height less that) */
  const drag = (ev: PointerEvent) => {
    if (dragFrom && ev.clientY !== dragFrom.y) moveTo(dragFrom.position + (dragFrom.y - ev.clientY) / (element.clientHeight - 24));
  };
  /** let go */
  const letGo = () => {
    if (!dragFrom) return;
    dragFrom = null;
    onHold(false);
  };
  /** the arrow keys move it by a hundredth */
  const nudge = (ev: KeyboardEvent) => {
    const step = ev.key === "ArrowUp" ? 0.01 : ev.key === "ArrowDown" ? -0.01 : 0;
    if (!step || disabled()) return;
    ev.preventDefault();
    moveTo(position + step);
  };
  const element = html<HTMLDivElement>`<div class=${classes("vf", more)} tabindex="0" role="slider" onpointerdown=${grab} onpointermove=${drag} onpointerup=${letGo} onpointercancel=${letGo} onkeydown=${nudge}>
    <i class="fill"></i><i class="hw" hidden></i><i class="cap"></i>
  </div>`;
  show(value);
  return Object.assign(element, { show });
}

/** A field for a name; `usual`: what it is called without one. Saved a moment after it was left, so that the tap that
 *  left it still meets its button. */
export function nameField(cls: string, value: string, usual: string, save: (name: string) => void): HTMLInputElement {
  /** keys stay in the field (they are no shortcuts here); Enter leaves it */
  const typed = (ev: KeyboardEvent) => {
    ev.stopPropagation();
    if (ev.key === "Enter") (ev.target as HTMLInputElement).blur();
  };
  /** the field left changed: saved a moment later */
  const changed = (ev: Event) => {
    const input = ev.target as HTMLInputElement;
    setTimeout(() => save(input.value.trim()), 250);
  };
  return html`<input class=${"nm " + cls} type="text" maxlength="60" placeholder=${usual} value=${value} enterkeyhint="done" onkeydown=${typed} onchange=${changed}>`;
}
