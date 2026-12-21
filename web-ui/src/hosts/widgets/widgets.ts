import { clamp01 } from "../../core/values/values.ts";
import { classes, html } from "../dom/dom.ts";
import "./widgets.css";

/** What can be chosen: the value and what its button says. */
export type Choices<T> = readonly (readonly [value: T, label: string, hint?: string])[];

/** A row of buttons, the chosen one marked. */
export function segmented<T>(choices: Choices<T>, chosen: T, choose: (value: T) => void): HTMLElement {
  const buttons = choices.map(([value, label, hint]) => {
    const isChosen = value === chosen;
    return html`<button class=${classes("segmented__button", isChosen && "segmented__button--chosen")} title=${hint ?? null} aria-pressed=${String(isChosen)} onclick=${() => choose(value)}>${label}</button>`;
  });
  return html`<div class="segmented">${buttons}</div>`;
}

/** A value between − and +. */
export function stepper(value: Node | string, steps: { less: () => void; more: () => void }): HTMLElement {
  return html`<div class="stepper">
    <button class="stepper__button" onclick=${steps.less}>−</button>
    <div class="stepper__value">${value}</div>
    <button class="stepper__button" onclick=${steps.more}>+</button>
  </div>`;
}

/** A slider where the range is known, else a number field; `onValue` with each value dragged or typed. */
export function numberInput(range: { min: number | null; max: number | null }, value: number, onValue: (value: number) => void): HTMLInputElement {
  const { min, max } = range;
  const changed = (event: Event) => {
    const input = event.target as HTMLInputElement;
    fillTrack(input);
    const typed = parseFloat(input.value);
    if (Number.isFinite(typed)) onValue(typed);
  };
  if (min === null || max === null || max <= min) return html`<input class="field" type="number" step="any" value=${value} oninput=${changed}>`;
  const slider = html<HTMLInputElement>`<input type="range" min=${min} max=${max} step=${(max - min) / 1000} value=${value} oninput=${changed}>`;
  fillTrack(slider);
  return slider;
}

/** Paints the blue part of a slider, after its value was set. */
export function fillTrack(slider: HTMLInputElement): void {
  if (slider.type !== "range") return;
  const min = Number(slider.min);
  const share = clamp01((Number(slider.value) - min) / (Number(slider.max) - min)) || 0;
  slider.style.setProperty("--p", String(share));
}

/** A field for a name; `usual`: what it is called without one. */
export function nameField(value: string, usual: string, save: (name: string) => void): HTMLInputElement {
  const leaveOnEnter = (event: KeyboardEvent) => {
    if (event.key === "Enter") (event.target as HTMLInputElement).blur();
  };
  // (a moment later: the tap that left the field still meets its button; the name as it was left, whatever is drawn meanwhile)
  const changed = (event: Event) => {
    const name = (event.target as HTMLInputElement).value.trim();
    setTimeout(() => save(name), 250);
  };
  return html`<input class="field name-field" type="text" maxlength="60" placeholder=${usual} value=${value} enterkeyhint="done" onkeydown=${leaveOnEnter} onchange=${changed}>`;
}

/** `act` as soon as `button` is pressed, not when it is let go: for what is timed by hand. */
export function onPress(button: HTMLElement, act: () => void): void {
  button.addEventListener("pointerdown", (event) => {
    if (event.button === 0) act();
  });
  // (by keyboard: the click then has no pointer)
  button.addEventListener("click", (event) => {
    if (event.detail === 0) act();
  });
}

/** How long a slot is held to store (ms; as long as it fills, widgets.css). */
const HOLD_MS = 600;

/** A button with two meanings: a tap recalls what is in the slot, holding it stores there. */
export function holdButton(label: string, act: { tap: () => void; hold: () => void }): HTMLButtonElement {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(timer);
    timer = undefined;
    button.classList.remove("hold-button--holding");
  };
  const hold = () => {
    letGo();
    act.hold();
    button.classList.add("hold-button--stored");
    setTimeout(() => button.classList.remove("hold-button--stored"), 300);
  };
  const press = (event: PointerEvent) => {
    event.preventDefault();
    button.classList.add("hold-button--holding");
    timer = setTimeout(hold, HOLD_MS);
  };
  /** let go before it stored */
  const release = () => {
    const tapped = timer !== undefined;
    letGo();
    if (tapped) act.tap();
  };
  const noMenu = (event: Event) => event.preventDefault();
  const button = html<HTMLButtonElement>`<button class="hold-button" title="tap: recall · hold: store" onpointerdown=${press} onpointerup=${release} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${noMenu}>${label}</button>`;
  return button;
}
