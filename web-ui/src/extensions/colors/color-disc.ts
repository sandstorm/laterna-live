import type { ParamOf } from "../../core/params/params.ts";
import { toHex } from "../../core/values/values.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import { placeOf, type Hsv } from "./model/color-wheel.ts";

/** What is done on the disc. */
export interface DiscHandlers {
  /** The pointer is at this place of the disc (0..1 from its left and its top). */
  onTurn(place: { x: number; y: number }): void;
  /** Touched (true) and let go. */
  onHold(held: boolean): void;
  /** Another colour's dot was tapped. */
  onPick(param: ParamOf<"color">): void;
}

/** The disc of hues with a dot per colour; the picked one's is larger and follows the pointer. */
export class ColorDisc {
  readonly element: HTMLElement;
  readonly #dots: ReadonlyMap<string, HTMLElement>;
  #disabled = false;

  constructor(colors: readonly ParamOf<"color">[], picked: ParamOf<"color">, handlers: DiscHandlers) {
    this.#dots = new Map(colors.map((color) => [color.name, dot(color, color.name === picked.name ? null : handlers.onPick)]));
    this.element = html`<div class="color-disc">${[...this.#dots.values()]}</div>`;
    this.#follow(handlers);
  }

  /** Puts the dot of the colour `name` where `color` is. */
  place(name: string, hsv: Hsv, color: readonly number[]): void {
    const { style } = this.#dots.get(name)!;
    const { x, y } = placeOf(hsv);
    style.left = `${x * 100}%`;
    style.top = `${y * 100}%`;
    style.background = toHex(color);
  }

  setDisabled(disabled: boolean): void {
    this.#disabled = disabled;
    this.element.classList.toggle("color-disc--off", disabled);
  }

  #follow({ onTurn, onHold }: DiscHandlers): void {
    const disc = this.element;
    const turn = (event: PointerEvent) => {
      const at = disc.getBoundingClientRect();
      onTurn({ x: (event.clientX - at.left) / at.width, y: (event.clientY - at.top) / at.height });
    };
    disc.onpointerdown = (event) => {
      if (this.#disabled) return;
      disc.setPointerCapture(event.pointerId);
      onHold(true);
      turn(event);
    };
    disc.onpointermove = (event) => {
      if (disc.hasPointerCapture(event.pointerId)) turn(event);
    };
    disc.onpointerup = disc.onpointercancel = () => onHold(false);
  }
}

/** `pick`: called with its colour when it is tapped (null: it is the picked one). */
function dot(color: ParamOf<"color">, pick: ((color: ParamOf<"color">) => void) | null): HTMLElement {
  const press = (event: Event) => {
    event.stopPropagation();
    pick?.(color);
  };
  const name = color.label.replace(/^col(?=.)/, "");
  return html`<button class=${classes("color-disc__dot", !pick && "color-disc__dot--picked")} title=${color.label} onpointerdown=${press}>${name}</button>`;
}
