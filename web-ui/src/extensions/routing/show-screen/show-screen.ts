import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import { SHOW } from "../../../hosts/window/window.ts";
import { applyBar } from "../apply-bar/apply-bar.ts";
import { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import "./show-screen.css";

const FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];

/** On the screen "Show" of Setup: what holds for the whole show. */
export class ShowScreen {
  readonly #model: RoutingModel;
  readonly #changes: CrucialChanges;
  readonly #frameRate = html<HTMLSelectElement>`<select class="routing__select" onchange=${() => this.#model.setFrameRate(Number(this.#frameRate.value))}></select>`;
  readonly #apply = html`<div></div>`;
  readonly #message = html`<div class="show-screen__message" role="status"></div>`;
  readonly element: HTMLElement;
  readonly #subscription: Disposable;

  constructor(model: RoutingModel, show: Show) {
    this.#model = model;
    this.element = html`<section class="show-screen">
      <label class="show-screen__row"><span class="show-screen__label">Frame rate</span>${this.#frameRate}</label>
      ${this.#apply}
      ${this.#message}
    </section>`;
    this.#changes = new CrucialChanges(model, show, { host: this.element, screen: SHOW });
    this.#subscription = model.onDidChange(() => this.#draw());
  }

  /** It is shown: takes what the show has. */
  start(): void {
    void this.#model.refresh();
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
    morphChildren(this.#apply, applyBar(this.#model, this.#changes));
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
