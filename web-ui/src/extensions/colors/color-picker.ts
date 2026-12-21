import type { ParamOf } from "../../core/params/params.ts";
import { fromHex, toHex } from "../../core/values/values.ts";
import type { ColorHarmony, ControlTarget } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import { fillTrack } from "../../hosts/widgets/widgets.ts";
import { ColorDisc } from "./color-disc.ts";
import { canConnect, colorOf, HARMONIES, hsvAfter, hsvAt, hsvOf, isColor, typedHex, type Hsv } from "./model/color-wheel.ts";
import "./colors.css";

/**
 * The picker of one colour: a disc for its hue and strength, a slider for its brightness, any colour by its number. The
 * scene's other colours are dots on the same disc; below, how they are connected, where the target offers that.
 */
export class ColorPicker {
  readonly element: HTMLElement;
  readonly #param: ParamOf<"color">;
  readonly #target: ControlTarget;
  readonly #others: readonly ParamOf<"color">[];
  readonly #disc: ColorDisc;
  readonly #bright = html<HTMLInputElement>`<input class="color-picker__input" type="range" min="0" max="1" step="0.005">`;
  readonly #hex = html<HTMLInputElement>`<input class="color-picker__input color-picker__hex" type="text" maxlength="7" spellcheck="false" autocomplete="off">`;
  readonly #note = html`<span class="color-picker__note"></span>`;
  readonly #moved = html`<p class="color-picker__moved"></p>`;
  readonly #harmonies: readonly HTMLElement[];
  #now: Hsv = { hue: 0, strong: 0, bright: 1 };
  #alpha = 1;
  /** In hand: what the target says does not move it. */
  #held = false;

  /** `pick`: another colour of the scene is wanted instead. */
  constructor(param: ParamOf<"color">, target: ControlTarget, pick: (param: ParamOf<"color">) => void) {
    this.#param = param;
    this.#target = target;
    const colors = target.scene.params.filter(isColor);
    this.#others = colors.filter(({ name }) => name !== param.name);
    this.#disc = new ColorDisc(colors, param, {
      onTurn: (place) => this.#change(hsvAt(place, this.#now)),
      onHold: (held) => this.#hold(held),
      onPick: pick,
    });
    this.#followInputs();
    this.#harmonies = target.harmony && canConnect(colors) ? harmonyButtons(target.harmony) : [];
    this.element = html`<div class="color-picker">
      <h4>${param.label}${this.#note}</h4>
      <div class="color-picker__row">${this.#disc.element}<div class="color-picker__side">
        <span>brightness</span>${this.#bright}<span>colour</span>${this.#hex}${this.#moved}
      </div></div>
      ${this.#harmonies.length ? html`<div class="color-picker__together"><h4>Colours together</h4><div class="segmented color-picker__harmonies">${this.#harmonies}</div></div>` : null}
    </div>`;
    this.sync();
  }

  /** Shows what the target has now; the colour in hand stays. */
  sync(): void {
    const { harmony, movedNote } = this.#target;
    for (const other of this.#others) {
      const color = this.#colorOf(other);
      this.#disc.place(other.name, hsvOf(color), color);
    }
    const isMoved = this.#target.isMoved(this.#param);
    this.#disc.setDisabled(isMoved);
    this.#bright.disabled = this.#hex.disabled = isMoved;
    this.#moved.textContent = isMoved ? (movedNote ?? "") : "";
    this.#note.textContent = harmony?.note?.() ?? "";
    this.#harmonies.forEach((button, k) => button.classList.toggle("segmented__button--chosen", HARMONIES[k][0] === harmony?.now()));
    if (this.#held) return;
    const color = this.#colorOf(this.#param);
    this.#now = hsvAfter(this.#now, color);
    this.#alpha = color[3] ?? 1;
    this.#showNow(color);
  }

  /** Lets go of what is in hand: it is closed, or shows another colour. */
  dispose(): void {
    this.#hold(false);
  }

  #colorOf(param: ParamOf<"color">): readonly number[] {
    const value = this.#target.valueOf(param);
    return Array.isArray(value) ? value : [0, 0, 0, 1];
  }

  #hold(held: boolean): void {
    if (held === this.#held) return;
    this.#held = held;
    this.#target.hold?.(this.#param, held);
  }

  /** Changed by hand: shown and set. */
  #change(next: Hsv): void {
    const color = colorOf(next, this.#alpha);
    this.#now = next;
    this.#showNow(color);
    this.#target.set(this.#param, color);
  }

  /** Shows the colour `color`, which `#now` is on the wheel. */
  #showNow(color: readonly number[]): void {
    this.#disc.place(this.#param.name, this.#now, color);
    if (document.activeElement !== this.#hex) this.#hex.value = toHex(color);
    this.#bright.value = String(this.#now.bright);
    fillTrack(this.#bright);
  }

  #followInputs(): void {
    const [bright, hex] = [this.#bright, this.#hex];
    bright.onpointerdown = () => this.#hold(true);
    bright.onpointerup = bright.onpointercancel = () => this.#hold(false);
    bright.oninput = () => this.#change({ ...this.#now, bright: Number(bright.value) });
    hex.onchange = () => {
      const typed = typedHex(hex.value);
      if (typed) this.#change(hsvOf(fromHex(typed)));
      hex.blur();
      this.#showNow(colorOf(this.#now, this.#alpha));
    };
  }
}

function harmonyButtons(harmony: ColorHarmony): HTMLElement[] {
  return HARMONIES.map(([each, label, hint]) => html`<button class="segmented__button" title=${hint} onclick=${() => harmony.choose(each)}>${label}</button>`);
}
