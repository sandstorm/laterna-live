import type { Outputs } from "../../../generated/index.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { outputCard } from "../output-card/output-card.ts";
import { meCard, multiviewCard } from "../sources/sources.ts";
import { surfaceCard } from "../surfaces/surface-card/surface-card.ts";
import type { TestImage } from "../test-image.ts";
import { addButtons } from "./add-buttons.ts";
import { OutputOrder } from "./output-order.ts";
import { Wires } from "./wires.ts";
import "./board.css";

/** What the board's cards work with. */
export interface BoardContext {
  readonly model: RoutingModel;
  readonly testImage: TestImage;
  readonly changes: CrucialChanges;
  openWizard(): void;
  /** Opens the surface's sections over the board. */
  arrange(surface: number): void;
  /** What is on program at the ME called `me`, as a picture; null: none. */
  programPicture(me: string): string | null;
}

/** What the cards on the board work with: a surface's card is small, open it shows its picture and buttons. */
export interface CardContext extends BoardContext {
  isOpen(surface: number): boolean;
  /** Opens the surface's card (others close), or closes it. */
  toggleOpen(surface: number): void;
}

/** What can be shown at the left, the surfaces in the middle, the outputs at the right, wires between. */
export class Board {
  readonly #context: CardContext;
  /** the surface whose card is open */
  #open: number | null = null;
  readonly #sources = html`<div class="board__column"></div>`;
  readonly #surfaces = html`<div class="board__column"></div>`;
  readonly #outputs = html`<div class="board__outputs"></div>`;
  readonly #add = html`<div class="board__add"></div>`;
  readonly #order: OutputOrder;
  readonly #wires: Wires;
  readonly element: HTMLElement;

  constructor(context: BoardContext) {
    this.#context = {
      ...context,
      isOpen: (surface) => this.#open === surface,
      toggleOpen: (surface) => {
        this.#open = this.#open === surface ? null : surface;
        this.draw();
      },
    };
    this.#order = new OutputOrder(context.model, this.#outputs, () => this.draw());
    const board = html`<div class="board">
      ${this.#sources}
      ${this.#surfaces}
      <div class="board__column">${this.#outputs}${this.#add}</div>
    </div>`;
    this.#wires = new Wires(board, context.model);
    this.element = html`<div class="routing__scroller">${board}</div>`;
  }

  draw(): void {
    const { info, draft } = this.#context.model;
    this.element.classList.toggle("routing__scroller--empty", !info);
    if (!info) return;
    morphChildren(this.#sources, this.#sourceCards(info));
    morphChildren(this.#surfaces, this.#surfaceCards());
    morphChildren(this.#outputs, this.#order.of(draft.routes).map((route) => outputCard(this.#context, { info, route, order: this.#order })));
    morphChildren(this.#add, addButtons(this.#context, info));
    this.#wires.drawSoon();
  }

  dispose(): void {
    this.#wires.dispose();
  }

  #sourceCards(info: Outputs): HTMLElement[] {
    const cards = [multiviewCard(this.#context.model, info.multiviewError), ...this.#context.model.draft.mes.map((me) => meCard(this.#context, me))];
    if (info.show) cards.push(html`<button class="board__add-me" onclick=${() => this.#context.changes.openMeSettings(null)}>+ ME</button>`);
    return cards;
  }

  /** The surfaces, and one more: on the first ME's program at once (a surface always has a feed). */
  #surfaceCards(): HTMLElement[] {
    const { model } = this.#context;
    const first = model.draft.mes[0]?.name;
    const add = () => first !== undefined && model.addSurface({ me: first, feed: "program" });
    return [
      ...model.draft.surfaces.map((surface) => surfaceCard(this.#context, surface)),
      html`<button class="board__add-surface" title="one feed, several displays" onclick=${add}>+ Surface</button>`,
    ];
  }
}
