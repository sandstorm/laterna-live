import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import { applyBar } from "./apply-bar/apply-bar.ts";
import { Board } from "./board/board.ts";
import { CrucialChanges } from "./dialogs/crucial-changes.ts";
import type { RoutingModel } from "./model/routing-model.ts";
import { TestImage } from "./test-image.ts";
import { Wizard } from "./wizard/wizard.ts";
import "./routing.css";

/** How often it looks at what changes by itself (ms). */
const REFRESH_MS = 2000;

/** The screen: the board, and the bar under it (test image, what was changed, what waits for Apply, undo). */
export class RoutingScreen {
  readonly #model: RoutingModel;
  readonly #testImage: TestImage;
  readonly #changes: CrucialChanges;
  readonly #wizard: Wizard;
  readonly #board: Board;
  readonly #bar = html`<footer class="routing__bar"></footer>`;
  readonly element = html`<section class="routing"></section>`;
  readonly #subscriptions: Disposable;
  #timer: ReturnType<typeof setInterval> | undefined;

  constructor(model: RoutingModel, show: Show) {
    this.#model = model;
    this.#testImage = new TestImage(model, show);
    this.#changes = new CrucialChanges(model, show, { host: this.element, screen: "routing" });
    this.#wizard = new Wizard(model, this.element);
    this.#board = new Board({ model, testImage: this.#testImage, changes: this.#changes, openWizard: () => this.#wizard.open() });
    this.element.append(this.#board.element, this.#bar);
    this.#subscriptions = Disposable.from(this.#testImage, this.#board, model.onDidChange(() => this.#draw()), this.#testImage.onDidChange(() => this.#drawBar()));
    this.#draw();
  }

  /** It is shown: takes the routing from the show, and looks again and again. */
  start(): void {
    if (this.#timer) return;
    this.#timer = setInterval(() => void this.#model.refresh(), REFRESH_MS);
    void this.#model.refresh();
  }

  /** Another screen is shown: no test image stays on, no dialog over the page. */
  stop(): void {
    if (!this.#timer) return;
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#testImage.stop();
    this.#wizard.leave();
    this.#changes.close();
  }

  dispose(): void {
    this.stop();
    this.#subscriptions.dispose();
  }

  #draw(): void {
    this.#board.draw();
    this.#drawBar();
    // (it may have been started on another device)
    if (this.#timer && this.#model.info?.setup?.running) this.#wizard.join();
  }

  #drawBar(): void {
    const { undoSteps, message } = this.#model;
    const { isOnAll } = this.#testImage;
    morphChildren(this.#bar, [
      html`<button class=${classes("routing__bar-button", isOnAll && "routing__bar-button--on")} aria-pressed=${String(isOnAll)} onclick=${() => this.#testImage.toggleAll()}>Test image on all outputs</button>`,
      html`<div class="routing__message" role="status">${message}</div>`,
      ...applyBar(this.#model, this.#changes),
      html`<button class="routing__bar-button routing__undo" disabled=${undoSteps === 0} onclick=${() => void this.#changes.undo()}>${undoSteps > 1 ? `undo (${undoSteps})` : "undo"}</button>`,
    ]);
  }
}
