import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { pixelsPerPixel, rounded, turnedTo, type Section } from "./geometry/section.ts";
import type { ShownSection } from "./shown-section.ts";
import "./inspector.css";

export interface InspectorOptions {
  /** One step to undo; null: no section, the output shows all of the surface. */
  onSet(key: string, section: Section | null): void;
}

/** The chosen output's section in numbers. Its proportions are always the display's. */
export class Inspector {
  readonly #options: InspectorOptions;
  readonly element = html`<aside class="inspector"></aside>`;

  constructor(options: InspectorOptions) {
    this.#options = options;
  }

  draw(shown: ShownSection | null): void {
    morphChildren(this.element, shown ? this.#contents(shown) : [html`<p class="inspector__note">Tap an output on the surface.</p>`]);
  }

  #contents({ key, name, section, display, hasSection }: ShownSection): HTMLElement[] {
    const set = (next: Section) => this.#options.onSet(key, rounded(next));
    const aspect = display.width / display.height;
    const scale = pixelsPerPixel(section, display);
    return [
      html`<h2 class="inspector__name">${name}</h2>`,
      html`<p class="inspector__note">${display.width} × ${display.height} pixels</p>`,
      html`<div class="inspector__numbers">
        ${number("X", section.x, (x) => set({ ...section, x }))}
        ${number("Y", section.y, (y) => set({ ...section, y }))}
        ${number("W", section.width, (width) => set({ ...section, width, height: width / aspect }), 16)}
        ${number("H", section.height, (height) => set({ ...section, height, width: height * aspect }), 16)}
        ${number("°", section.angle, (angle) => set(turnedTo(section, angle)))}
      </div>`,
      html`<div class="inspector__buttons">
        <button class="inspector__button" onclick=${() => set(turnedTo(section, section.angle - 90))}>↺ 90°</button>
        <button class="inspector__button" onclick=${() => set(turnedTo(section, section.angle + 90))}>↻ 90°</button>
        <button class="inspector__button" onclick=${() => set({ ...section, ...display })}>1:1 pixels</button>
        <button class="inspector__button" disabled=${!hasSection} onclick=${() => this.#options.onSet(key, null)}>Whole surface</button>
      </div>`,
      html`<p class=${classes("inspector__note", scale < 0.99 && "inspector__note--warning")}>${sharpness(scale)}</p>`,
    ];
  }
}

function number(label: string, value: number, set: (value: number) => void, min?: number): HTMLElement {
  const change = (event: Event) => {
    const input = event.currentTarget as HTMLInputElement;
    const typed = input.valueAsNumber;
    if (Number.isFinite(typed) && (min === undefined || typed >= min)) set(typed);
    else input.value = String(value);
  };
  return html`<label class="inspector__number"><span class="inspector__label">${label}</span><input class="field inspector__input" type="number" step="any" value=${value} onchange=${change}></label>`;
}

/** What the display makes of the surface's pixels. */
function sharpness(scale: number): string {
  if (scale < 0.99) return `Enlarged to ${Math.round(100 / scale)} %: a little soft.`;
  if (scale > 1.01) return `Made smaller, to ${Math.round(100 / scale)} %.`;
  return "Pixel for pixel.";
}
