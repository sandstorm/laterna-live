import { classes, html } from "../../../../hosts/dom/dom.ts";
import { CORNERS, type Corner, type Size } from "../geometry/section.ts";
import type { ShownSection } from "../shown-section.ts";
import "./section-box.css";

/** What is pulled: the whole section, a corner, or the handle that turns it. */
export type Grip = "all" | "turn" | Corner;

export interface SectionBoxOptions {
  readonly key: string;
  onGrab(event: PointerEvent, grip: Grip): void;
  onKey(event: KeyboardEvent): void;
  onKeyUp(event: KeyboardEvent): void;
}

/** An output's rectangle on the surface, with its handles while it is chosen. It stays the same element, also while it is
 *  dragged. */
export class SectionBox {
  readonly #name = html`<b class="section-box__name"></b>`;
  readonly element: HTMLElement;

  constructor({ key, onGrab, onKey, onKeyUp }: SectionBoxOptions) {
    const corners = CORNERS.map((corner) => {
      const place = `${corner.bottom ? "bottom" : "top"}-${corner.right ? "right" : "left"}`;
      return html`<i class=${classes("section-box__corner", `section-box__corner--${place}`)} onpointerdown=${(event: PointerEvent) => onGrab(event, corner)}></i>`;
    });
    this.element = html`<div class="section-box" data-output=${key} tabindex="0" role="button" onpointerdown=${(event: PointerEvent) => onGrab(event, "all")} onkeydown=${onKey} onkeyup=${onKeyUp}>
      ${this.#name}<i class="section-box__turn" title="turn it" onpointerdown=${(event: PointerEvent) => onGrab(event, "turn")}></i>${corners}
    </div>`;
  }

  draw({ name, color, section }: ShownSection, surface: Size, isChosen: boolean): void {
    const { style } = this.element;
    const share = (pixels: number, of: number) => `${(pixels / of) * 100}%`;
    style.left = share(section.x - section.width / 2, surface.width);
    style.top = share(section.y - section.height / 2, surface.height);
    style.width = share(section.width, surface.width);
    style.height = share(section.height, surface.height);
    style.transform = `rotate(${section.angle}deg)`;
    style.setProperty("--color", color);
    this.#name.textContent = name;
    this.element.setAttribute("aria-label", `section of ${name}`);
    this.element.setAttribute("aria-pressed", String(isChosen));
    this.element.classList.toggle("section-box--chosen", isChosen);
  }
}
