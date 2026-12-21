import { Disposable } from "../../../core/disposable/disposable.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import "./show-screen.css";

const FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];

/** On the screen "Show" of Setup: what holds for the whole show. */
export class ShowScreen {
  readonly #model: RoutingModel;
  readonly #frameRate = html<HTMLSelectElement>`<select class="routing__select" onchange=${() => this.#model.setFrameRate(Number(this.#frameRate.value))}></select>`;
  readonly element = html`<section class="show-screen">
    <label class="show-screen__row"><span class="show-screen__label">Frame rate</span>${this.#frameRate}</label>
  </section>`;
  readonly #subscription: Disposable;

  constructor(model: RoutingModel) {
    this.#model = model;
    this.#subscription = model.onDidChange(() => this.#draw());
  }

  /** It is shown: takes what the show has. */
  start(): void {
    void this.#model.refresh();
  }

  dispose(): void {
    this.#subscription.dispose();
  }

  #draw(): void {
    const { info } = this.#model;
    this.#frameRate.disabled = !info;
    if (info) this.#drawFrameRate();
  }

  /** The usual rates and the show's own. */
  #drawFrameRate(): void {
    const now = this.#model.draft.frameRate;
    const rates = [...new Set([...FRAME_RATES, now])].sort((a, b) => a - b);
    morphChildren(this.#frameRate, rates.map((rate) => html`<option value=${rate}>${rate} fps</option>`));
    this.#frameRate.value = String(now);
  }
}
