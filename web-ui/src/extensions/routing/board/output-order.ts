import { followPointer } from "../../../hosts/pointer-drag/pointer-drag.ts";
import { outputKey, type OutputRoute } from "../model/outputs/output.ts";
import type { RoutingModel } from "../model/routing-model.ts";

/** An output's card dragged by its grip to another place among the others. */
export class OutputOrder {
  readonly #model: RoutingModel;
  readonly #cards: HTMLElement;
  readonly #redraw: () => void;
  /** The outputs' keys while one is dragged. */
  #keys: string[] | null = null;
  dragged: string | null = null;

  /** `cards`: what holds the cards (`data-output`: an output's key). */
  constructor(model: RoutingModel, cards: HTMLElement, redraw: () => void) {
    this.#model = model;
    this.#cards = cards;
    this.#redraw = redraw;
  }

  /** The outputs in the order they are seen in now. */
  of(routes: readonly OutputRoute[]): readonly OutputRoute[] {
    const keys = this.#keys;
    if (!keys) return routes;
    return [...routes].sort((a, b) => keys.indexOf(outputKey(a)) - keys.indexOf(outputKey(b)));
  }

  drag(down: PointerEvent, key: string): void {
    if (down.button !== 0) return;
    down.preventDefault();
    const others = this.#model.draft.routes.map(outputKey).filter((each) => each !== key);
    followPointer(down, this.#cards, {
      move: ({ clientY }) => {
        const place = this.#placeAt(clientY, key);
        this.dragged = key;
        this.#keys = [...others.slice(0, place), key, ...others.slice(place)];
        this.#redraw();
      },
      done: ({ isKept }) => {
        const keys = this.#keys;
        this.#keys = this.dragged = null;
        if (keys && isKept) this.#model.reorder(keys);
        this.#redraw();
      },
    });
  }

  /** How many of the other cards are above `y` with their middle. (They are not equally high: with their edges the two would change
   *  places again and again.) */
  #placeAt(y: number, key: string): number {
    const cards = [...this.#cards.querySelectorAll<HTMLElement>("[data-output]")];
    return cards.filter((card) => {
      const { top, height } = card.getBoundingClientRect();
      return card.dataset.output !== key && top + height / 2 < y;
    }).length;
  }
}
