import { svg } from "../../../hosts/dom/dom.ts";
import { findOutput } from "../model/plan/plan.ts";
import { findSurface } from "../model/plan/surfaces.ts";
import { sourceKey, type OutputRoute } from "../model/outputs/output.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { sourceColor } from "../sources/source-color.ts";
import { outputColor } from "../surfaces/sections-of.ts";

/** Where a wire ends, from the top of the card it goes to (px). */
const AT_CARD = 24;

/** The wires from what is shown (`data-source`) to the surfaces (`data-surface`) and the outputs (`data-output`), and from the
 *  surfaces to their outputs, each in its own colour; from where the cards are now. */
export class Wires {
  readonly #board: HTMLElement;
  readonly #model: RoutingModel;
  readonly #svg = svg`<svg class="board__wires"></svg>`;
  readonly #resized: ResizeObserver | null;

  constructor(board: HTMLElement, model: RoutingModel) {
    this.#board = board;
    this.#model = model;
    board.prepend(this.#svg);
    // (also when the screen is shown: it had no size before)
    this.#resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#draw());
    this.#resized?.observe(board);
  }

  drawSoon(): void {
    requestAnimationFrame(() => this.#draw());
  }

  dispose(): void {
    this.#resized?.disconnect();
  }

  #draw(): void {
    if (!this.#board.offsetWidth) return;
    const old: SVGElement[] = [];
    const now: SVGElement[] = [];
    for (const card of this.#board.querySelectorAll<HTMLElement>("[data-surface]")) now.push(...this.#surfaceWire(card));
    for (const card of this.#board.querySelectorAll<HTMLElement>("[data-output]")) {
      const route = findOutput(this.#model.draft, card.dataset.output!);
      if (!route) continue;
      const before = this.#model.before(route);
      if (before) old.push(...this.#wire(this.#from(before), card, OLD));
      if (route.open) now.push(...this.#wire(this.#from(route), card, this.#look(card, route)));
    }
    this.#svg.replaceChildren(...old, ...now);
  }

  /** From the surface's feed. */
  #surfaceWire(card: HTMLElement): SVGElement[] {
    const { draft } = this.#model;
    const surface = findSurface(draft, Number(card.dataset.surface));
    if (!surface) return [];
    const color = sourceColor(draft, surface);
    return this.#wire(this.#board.querySelector(`[data-source="${CSS.escape(sourceKey(surface))}"]`), card, { color, width: 2.5, dashes: null, opacity: null });
  }

  /** Where the route's wire comes from: its surface's card, else its feed. */
  #from(route: OutputRoute): Element | null {
    if (route.surface !== undefined) return this.#board.querySelector(`[data-surface="${route.surface}"]`);
    return this.#board.querySelector(`[data-source="${CSS.escape(sourceKey(route))}"]`);
  }

  #look(card: HTMLElement, route: OutputRoute): WireLook {
    const color = outputColor(this.#model.draft, route) ?? getComputedStyle(card).getPropertyValue("--source-color");
    return { color, width: this.#model.selected === card.dataset.output ? 4 : 2.5, dashes: route.ftb ? null : "6 5", opacity: null };
  }

  /** A curve, and a dot where it ends. */
  #wire(source: Element | null, card: HTMLElement, { color, width, dashes, opacity }: WireLook): SVGElement[] {
    if (!source) return [];
    const board = this.#board.getBoundingClientRect();
    const from = source.getBoundingClientRect();
    const to = card.getBoundingClientRect();
    const [x1, y1] = [from.right - board.left, from.top + from.height / 2 - board.top];
    const [x2, y2] = [to.left - board.left, to.top + AT_CARD - board.top];
    const bend = Math.max(30, (x2 - x1) / 2);
    return [
      svg`<path d=${`M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`} fill="none" stroke=${color} stroke-width=${width} opacity=${opacity} stroke-dasharray=${dashes} />`,
      svg`<circle cx=${x2} cy=${y2} r="4" fill=${color} />`,
    ];
  }
}

interface WireLook {
  readonly color: string;
  readonly width: number;
  readonly dashes: string | null;
  readonly opacity: number | null;
}

/** Where it was before the last change. */
const OLD: WireLook = { color: "#777", width: 2, dashes: "3 5", opacity: 0.6 };
