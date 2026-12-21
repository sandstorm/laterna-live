import { Disposable } from "../../core/disposable/disposable.ts";
import { html } from "../../hosts/dom/dom.ts";
import { Board } from "./board/board.ts";
import type { CrucialChanges } from "./dialogs/crucial-changes.ts";
import type { RoutingModel } from "./model/routing-model.ts";
import type { TestImage } from "./test-image.ts";
import { Wizard } from "./wizard/wizard.ts";
import "./routing.css";

/** How often it looks at what changes by itself (ms). */
const REFRESH_MS = 2000;

/** The screen: the board. */
export class RoutingScreen {
  readonly #model: RoutingModel;
  readonly #wizard: Wizard;
  readonly #board: Board;
  readonly element = html`<section class="routing"></section>`;
  readonly #subscriptions: Disposable;
  #timer: ReturnType<typeof setInterval> | undefined;

  constructor(model: RoutingModel, { testImage, changes }: { testImage: TestImage; changes: CrucialChanges }) {
    this.#model = model;
    this.#wizard = new Wizard(model, this.element);
    this.#board = new Board({ model, testImage, changes, openWizard: () => this.#wizard.open() });
    this.element.append(this.#board.element);
    this.#subscriptions = Disposable.from(this.#board, model.onDidChange(() => this.#draw()));
    this.#draw();
  }

  /** It is shown: takes the routing from the show, and looks again and again. */
  start(): void {
    if (this.#timer) return;
    this.#timer = setInterval(() => void this.#model.refresh(), REFRESH_MS);
    void this.#model.refresh();
  }

  /** Another screen is shown: no dialog over the page. */
  stop(): void {
    if (!this.#timer) return;
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#wizard.leave();
  }

  dispose(): void {
    this.stop();
    this.#subscriptions.dispose();
  }

  #draw(): void {
    this.#board.draw();
    // (it may have been started on another device)
    if (this.#timer && this.#model.info?.setup?.running) this.#wizard.join();
  }
}
