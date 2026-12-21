import { Disposable } from "../../../core/disposable/disposable.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import type { TestImage } from "../test-image.ts";
import { applyBar } from "./apply-bar.ts";
import "./setup-bar.css";

interface SetupBarContext {
  readonly model: RoutingModel;
  readonly testImage: TestImage;
  readonly changes: CrucialChanges;
}

/** Under Routing, Surfaces and Show, the same on each: the test image, what was changed, what waits for Apply, undo. */
export class SetupBar {
  readonly #context: SetupBarContext;
  readonly element = html`<footer class="setup-bar"></footer>`;
  readonly #subscriptions: Disposable;

  constructor(context: SetupBarContext) {
    this.#context = context;
    const draw = () => this.#draw();
    this.#subscriptions = Disposable.from(context.model.onDidChange(draw), context.testImage.onDidChange(draw));
    this.#draw();
  }

  dispose(): void {
    this.#subscriptions.dispose();
  }

  #draw(): void {
    const { model, testImage, changes } = this.#context;
    const { undoSteps, message } = model;
    const { isOnAll } = testImage;
    morphChildren(this.element, [
      html`<button class=${classes("setup-bar__button", isOnAll && "setup-bar__button--on")} aria-pressed=${String(isOnAll)} onclick=${() => testImage.toggleAll()}>Test image on all outputs</button>`,
      html`<div class="setup-bar__message" role="status">${message}</div>`,
      ...applyBar(model, changes),
      html`<button class="setup-bar__button setup-bar__undo" disabled=${undoSteps === 0} onclick=${() => void changes.undo()}>${undoSteps > 1 ? `Undo (${undoSteps})` : "Undo"}</button>`,
    ]);
  }
}
