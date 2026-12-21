import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import "./show-screen.css";

const FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];

/** On the screen "Show" of Setup: what holds for the whole show. */
export class ShowScreen {
  readonly #model: RoutingModel;
  readonly #changes: CrucialChanges;
  readonly #frameRate = html<HTMLSelectElement>`<select class="routing__select" onchange=${() => void this.#chooseFrameRate()}></select>`;
  readonly #message = html`<div class="show-screen__message" role="status"></div>`;
  readonly element: HTMLElement;
  readonly #subscription: Disposable;

  constructor(model: RoutingModel, show: Show) {
    this.#model = model;
    this.element = html`<section class="show-screen">
      <label class="show-screen__row"><span class="show-screen__label">Frame rate</span>${this.#frameRate}</label>
      ${this.#message}
    </section>`;
    this.#changes = new CrucialChanges(model, show, this.element);
    this.#subscription = model.onDidChange(() => this.#draw());
  }

  /** It is shown: takes what the show has. */
  start(): void {
    void this.#model.load();
  }

  /** Another screen is shown: no dialog over the page. */
  stop(): void {
    this.#changes.close();
  }

  dispose(): void {
    this.stop();
    this.#subscription.dispose();
  }

  #draw(): void {
    const { info, message } = this.#model;
    this.#message.textContent = message;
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

  async #chooseFrameRate(): Promise<void> {
    await this.#changes.setFrameRate(Number(this.#frameRate.value));
    // (what the show has: the chosen rate, or the one before when it was cancelled)
    this.#drawFrameRate();
  }
}
