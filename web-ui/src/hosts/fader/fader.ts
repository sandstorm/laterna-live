import type { FaderView } from "../../generated/index.ts";
import { clamp01 } from "../../core/values/values.ts";
import { classes, html } from "../dom/dom.ts";
import "./fader.css";

/** What a vertical fader moves. */
export interface FaderOptions {
  readonly min: number;
  readonly max: number;
  readonly value: number;
  /** While it is dragged. */
  onValue(value: number): void;
  /** Touched (true) and let go. */
  onHold?(held: boolean): void;
  /** "hue": around the hues, white at the top, black at the bottom. */
  readonly look?: "hue";
}

/** The cap's height (px, as in fader.css): it goes the fader's height less that. */
const CAP = 24;

/** A vertical fader as on the APC, up is more. A drag moves it from where it is: a touch alone changes nothing. */
export class Fader {
  readonly element: HTMLElement;
  /** Under it: which fader of the APC moves it. */
  readonly number = html`<span class="fader-number"></span>`;
  readonly #hardware = html`<i class="fader__hardware" hidden></i>`;
  readonly #options: FaderOptions;
  #position = 0;
  #drag: { y: number; position: number } | null = null;
  #disabled = false;

  constructor(options: FaderOptions) {
    this.#options = options;
    this.element = html`<div class=${classes("fader", options.look && `fader--${options.look}`)} tabindex="0" role="slider"
        onpointerdown=${(event: PointerEvent) => this.#grab(event)} onpointermove=${(event: PointerEvent) => this.#move(event)}
        onpointerup=${() => this.#letGo()} onpointercancel=${() => this.#letGo()} onkeydown=${(event: KeyboardEvent) => this.#nudge(event)}>
      <i class="fader__fill"></i>${this.#hardware}<i class="fader__cap"></i>
    </div>`;
    this.show(options.value);
  }

  /** It is in hand: what the show says does not move it. */
  get held(): boolean {
    return this.#drag !== null;
  }

  show(value: number): void {
    const { min, max } = this.#options;
    this.#position = clamp01((value - min) / (max - min)) || 0;
    this.element.style.setProperty("--p", String(this.#position));
  }

  /** It does not move (the beat or the sound does). */
  setDisabled(disabled: boolean): void {
    this.#disabled = disabled;
    this.element.classList.toggle("fader--off", disabled);
  }

  /** Fader `n` of the APC moves it (null: none): where that is until it has picked up the value. */
  mark(hardware: FaderView | null, n: number): void {
    this.#hardware.hidden = hardware?.hardware == null || hardware.pickedUp;
    this.#hardware.style.setProperty("--hardware", String(hardware?.hardware ?? 0));
    this.number.textContent = hardware ? `fader ${n}` : "";
    this.number.classList.toggle("fader-number--picked-up", !!hardware?.pickedUp);
  }

  #moveTo(position: number): void {
    const { min, max } = this.#options;
    this.show(min + clamp01(position) * (max - min));
    this.#options.onValue(min + this.#position * (max - min));
  }

  #grab(event: PointerEvent): void {
    if (this.#disabled) return;
    this.element.setPointerCapture(event.pointerId);
    this.#drag = { y: event.clientY, position: this.#position };
    this.#options.onHold?.(true);
  }

  #move(event: PointerEvent): void {
    if (!this.#drag || event.clientY === this.#drag.y) return;
    this.#moveTo(this.#drag.position + (this.#drag.y - event.clientY) / (this.element.clientHeight - CAP));
  }

  #letGo(): void {
    if (!this.#drag) return;
    this.#drag = null;
    this.#options.onHold?.(false);
  }

  /** The arrow keys move it by a hundredth. */
  #nudge(event: KeyboardEvent): void {
    const step = event.key === "ArrowUp" ? 0.01 : event.key === "ArrowDown" ? -0.01 : 0;
    if (!step || this.#disabled) return;
    event.preventDefault();
    this.#moveTo(this.#position + step);
  }
}
