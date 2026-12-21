import type { Outputs } from "../../../generated/index.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { outputCard } from "../output-card/output-card.ts";
import { meCard, multiviewCard } from "../sources/sources.ts";
import type { TestImage } from "../test-image.ts";
import { addButtons } from "./add-buttons.ts";
import { Wires } from "./wires.ts";
import "./board.css";

/** What the board's cards work with. */
export interface BoardContext {
  readonly model: RoutingModel;
  readonly testImage: TestImage;
  readonly changes: CrucialChanges;
  openWizard(): void;
}

const FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];

/** What can be shown at the left, the outputs at the right, wires between. */
export class Board {
  readonly #context: BoardContext;
  readonly #frameRate = html<HTMLSelectElement>`<select class="routing__select board__frame-rate" onchange=${() => void this.#chooseFrameRate()}></select>`;
  readonly #sources = html`<div></div>`;
  readonly #outputs = html`<div class="board__outputs"></div>`;
  readonly #add = html`<div class="board__add"></div>`;
  readonly #wires: Wires;
  readonly element: HTMLElement;

  constructor(context: BoardContext) {
    this.#context = context;
    const board = html`<div class="board">
      <div>
        <div class="board__head"><h2 class="board__heading">MEs, their feeds, the multiview</h2></div>
        ${this.#sources}
      </div>
      <div>
        <div class="board__head"><h2 class="board__heading">Outputs</h2><label class="board__rate">Show frame rate${this.#frameRate}</label></div>
        ${this.#outputs}${this.#add}
      </div>
    </div>`;
    this.#wires = new Wires(board, context.model);
    this.element = html`<div class="routing__scroller">${board}</div>`;
  }

  draw(): void {
    const { info, draft } = this.#context.model;
    this.element.classList.toggle("routing__scroller--empty", !info);
    if (!info) return;
    this.#drawFrameRate(draft.frameRate);
    morphChildren(this.#sources, this.#sourceCards(info));
    // (windows first, then as they are listed)
    const routes = [...draft.routes].sort((a, b) => Number(!!b.window) - Number(!!a.window));
    morphChildren(this.#outputs, routes.map((route) => outputCard(this.#context, info, route)));
    morphChildren(this.#add, addButtons(this.#context, info));
    this.#wires.drawSoon();
  }

  dispose(): void {
    this.#wires.dispose();
  }

  #sourceCards(info: Outputs): HTMLElement[] {
    const cards = info.mes.map((me) => meCard(this.#context, info, me));
    if (info.windows) cards.push(multiviewCard(this.#context.model));
    if (info.show) cards.push(html`<button class="board__add-me" onclick=${() => this.#context.changes.openMeSettings(null)}>+ ME</button>`);
    return cards;
  }

  /** The usual rates and the show's own. */
  #drawFrameRate(now: number): void {
    const rates = [...new Set([...FRAME_RATES, now])].sort((a, b) => a - b);
    morphChildren(this.#frameRate, rates.map((rate) => html`<option value=${rate}>${rate} fps</option>`));
    this.#frameRate.value = String(now);
  }

  async #chooseFrameRate(): Promise<void> {
    await this.#context.changes.setFrameRate(Number(this.#frameRate.value));
    // (what the show has: the chosen rate, or the one before when it was cancelled)
    this.#drawFrameRate(this.#context.model.draft.frameRate);
  }
}
