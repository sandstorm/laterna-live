import type { WizardAnswer, WizardRequest, WizardState } from "../../../generated/index.ts";
import { getJson, postJson } from "../../../hosts/connection/connection.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { openDialog } from "../../../hosts/dialog/dialog.ts";
import { NOT_REACHABLE, type RoutingModel } from "../model/routing-model.ts";
import { cardsOffAir, endPage, firstPage, questionPage, waitingPage, type WizardActions } from "./pages.ts";
import { ResultPage } from "./result-page.ts";
import "./wizard.css";

/** How often it asks what to show; that also tells the show that someone is there (ms). */
const LOOK_MS = 500;
/** `/setup?simulate`: a made-up card. (Read as the page loads: later the address is another.) */
const IS_SIMULATED = new URLSearchParams(location.search).has("simulate");

/**
 * The DeckLink wizard: one question at a time (which connector is which, format, fill + key), run by the show. Any device
 * that has this screen open shows it.
 */
export class Wizard {
  readonly #model: RoutingModel;
  readonly #host: HTMLElement;
  #dialog: HTMLDialogElement | null = null;
  #lookAgain: ReturnType<typeof setInterval> | undefined;
  /** the question that is shown: drawn again only for another one, so that a tap keeps its button and a list its place */
  #shown = "";
  /** buttons that wait for the next question */
  #waiting: HTMLButtonElement[] = [];
  readonly #actions: WizardActions = {
    cancel: () => this.#request({ do: "cancel" }),
    close: () => this.#end(),
  };

  constructor(model: RoutingModel, host: HTMLElement) {
    this.#model = model;
    this.#host = host;
  }

  /** The first page: what it does, and which outputs go off air meanwhile. */
  open(): void {
    const { applied, info } = this.#model;
    if (!info) return;
    const start = () => void this.#start();
    this.#show(firstPage({ isSimulated: IS_SIMULATED, offAir: IS_SIMULATED ? [] : cardsOffAir(applied, info) }, start, () => this.leave()));
  }

  /** It runs, perhaps started on another device: shown here too. */
  join(): void {
    if (this.#lookAgain || this.#dialog) return;
    this.#follow();
  }

  /** Not shown here any more; the show goes on with it, or ends it when nobody looks. */
  leave(): void {
    clearInterval(this.#lookAgain);
    this.#lookAgain = undefined;
    this.#shown = "";
    this.#dialog?.close();
    this.#dialog = null;
  }

  async #start(): Promise<void> {
    const state = await this.#ask({ do: "start", simulate: IS_SIMULATED });
    if (state && !state.error) this.#follow();
  }

  #follow(): void {
    this.#lookAgain ??= setInterval(() => void this.#ask(), LOOK_MS);
    if (!this.#dialog) this.#show(waitingPage(this.#actions));
    void this.#ask();
  }

  /** It ended: the routing as it is now. */
  #end(): void {
    this.leave();
    void this.#model.load();
  }

  #show(page: HTMLElement): void {
    this.#waiting = [];
    if (this.#dialog) return this.#dialog.replaceChildren(page);
    const dialog = (this.#dialog = openDialog(this.#host, page, "wizard"));
    // Esc must not hide it while it runs
    dialog.addEventListener("cancel", (event) => this.#lookAgain && event.preventDefault());
    // (told late: another one may be open by then)
    dialog.addEventListener("close", () => {
      if (this.#dialog === dialog) this.#dialog = null;
    });
  }

  /** An answer or cancel: the buttons wait for what comes next. */
  #request(request: WizardRequest): void {
    this.#waiting = [...this.#dialog!.querySelectorAll("button")].filter((button) => !button.disabled);
    for (const button of this.#waiting) button.disabled = true;
    void this.#ask(request);
  }

  /** Asks the show (or tells it something) and shows what it says. */
  async #ask(request?: WizardRequest): Promise<WizardState | null> {
    try {
      const state = request ? await postJson<WizardState>("/api/setup", request) : await getJson<WizardState>("/api/setup");
      if (state.error) this.#showError(state.error);
      else if (this.#dialog) this.#showState(state);
      return state;
    } catch {
      this.#showError(NOT_REACHABLE);
      return null;
    }
  }

  /** Under the question, which can be answered again. */
  #showError(text: string): void {
    this.#dialog?.querySelector(".wizard__error")?.remove();
    this.#dialog?.append(html`<p class="wizard__text wizard__text--warning wizard__error">${text}</p>`);
    for (const button of this.#waiting) button.disabled = false;
    this.#waiting = [];
  }

  #showState(state: WizardState): void {
    const key = JSON.stringify([state.running, state.question ? state.n : null, state.ended]);
    if (key === this.#shown) return;
    this.#shown = key;
    this.#show(this.#pageOf(state));
    this.#showLikely();
  }

  #pageOf({ running, question, ended, n }: WizardState): HTMLElement {
    if (!running) return endPage(!!ended?.ok, ended?.text ?? "", this.#actions);
    if (!question) return waitingPage(this.#actions);
    const answer = (given: WizardAnswer) => this.#request({ do: "answer", n, answer: given });
    if ("result" in question) return new ResultPage({ result: question.result, mes: this.#model.info!.mes, answer, cancel: this.#actions.cancel }).element;
    return questionPage(question, answer, this.#actions);
  }

  /** The likely choice in sight. (Not `scrollIntoView`: it would move the page too.) */
  #showLikely(): void {
    const likely = this.#dialog?.querySelector<HTMLElement>(".wizard__choice--likely");
    const choices = likely?.parentElement;
    if (likely && choices) choices.scrollTop = likely.offsetTop - choices.offsetTop - 60;
  }
}
