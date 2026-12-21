import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import { Board } from "./board/board.ts";
import type { CrucialChanges } from "./dialogs/crucial-changes.ts";
import type { RoutingModel } from "./model/routing-model.ts";
import { ArrangeDialog } from "./surfaces/arrange-dialog.ts";
import { programPicture } from "./surfaces/program-picture.ts";
import type { TestImage } from "./test-image.ts";
import { Wizard } from "./wizard/wizard.ts";
import "./routing.css";

/** How often it looks at what changes by itself (ms). */
const REFRESH_MS = 2000;

/** The screen: the board; a surface is arranged in a dialog over it. */
export class RoutingScreen {
  readonly #model: RoutingModel;
  readonly #wizard: Wizard;
  readonly #board: Board;
  readonly #arrange: ArrangeDialog;
  readonly element = html`<section class="routing"></section>`;
  readonly #subscriptions: Disposable;
  #timer: ReturnType<typeof setInterval> | undefined;
  /** the pictures of what is on program at the surfaces' MEs, as last drawn */
  #pictures = "";

  /** `dialogs`: where the dialogs are put. */
  constructor(model: RoutingModel, show: Show, { testImage, changes, dialogs }: { testImage: TestImage; changes: CrucialChanges; dialogs: HTMLElement }) {
    this.#model = model;
    this.#wizard = new Wizard(model, this.element);
    this.#arrange = new ArrangeDialog(model, show, { testImage, host: dialogs });
    this.#board = new Board({
      model,
      testImage,
      changes,
      openWizard: () => this.#wizard.open(),
      arrange: (surface) => this.#arrange.open(surface),
      programPicture: (me) => programPicture(show, model.draft, me),
    });
    this.element.append(this.#board.element);
    this.#subscriptions = Disposable.from(this.#board, this.#arrange, model.onDidChange(() => this.#draw()), show.onDidChange(["live"], () => this.#drawPictures(show)));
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
    this.#arrange.close();
  }

  dispose(): void {
    this.stop();
    this.#subscriptions.dispose();
  }

  /** Draws again when another scene went on program at a surface's ME (the live state changes much more often). */
  #drawPictures(show: Show): void {
    const pictures = this.#model.draft.surfaces.map(({ me }) => programPicture(show, this.#model.draft, me)).join("\n");
    if (pictures === this.#pictures) return;
    this.#pictures = pictures;
    this.#draw();
  }

  #draw(): void {
    this.#board.draw();
    // (it may have been started on another device)
    if (this.#timer && this.#model.info?.setup?.running) this.#wizard.join();
  }
}
