import type { SetupMe, WizardAnswer, WizardResult } from "../../../generated/index.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import { fitsHeight } from "../model/outputs/decklink.ts";
import { feedsOf } from "../model/outputs/feeds.ts";
import { USUAL_DSKS } from "../model/mes/me-edits.ts";
import { cardPicture } from "./card-picture.ts";
import { warning } from "./pages.ts";

interface ResultContext {
  readonly result: WizardResult;
  readonly mes: SetupMe[];
  answer(given: WizardAnswer): void;
  cancel(): void;
}

/** The cabling, and what the new outputs show: an ME and its feed. */
export class ResultPage {
  readonly #context: ResultContext;
  readonly element = html`<div></div>`;
  #me: SetupMe;
  #feed: string;

  constructor(context: ResultContext) {
    this.#context = context;
    this.#me = context.mes[0];
    this.#feed = context.result.goal === "fill" ? "program" : "dsks";
    this.#draw();
  }

  #draw(): void {
    const { result, answer, cancel } = this.#context;
    const { mode, goal, checked, simulated, replaces } = result;
    const me = this.#me;
    const finish = () => answer({ me: this.#me.name, feed: this.#feed });
    morphChildren(this.element, [
      html`<div class="wizard__step">Your cables</div>`,
      html`<h3 class="wizard__prompt">${mode}</h3>`,
      cardPicture(result.cables),
      ...result.lines.map((line) => html`<p class="wizard__text">${line}</p>`),
      ...(checked ? [] : [warning("The connectors are the expected ones, not checked with the test picture.")]),
      ...(goal === "fill" ? [] : [html`<p class="wizard__text">Set the keyer or mixer to premultiplied (“shaped”) fill.</p>`]),
      this.#menus(),
      ...(fitsHeight(mode, me.size[1]) ? [] : [warning(`${me.name} is ${me.size[0]}×${me.size[1]}: ${mode} may not fit`)]),
      ...(replaces.length && !simulated ? [warning(`Goes from the show: ${replaces.join(", ")}`)] : []),
      html`<div class="dialog__buttons">
        <button class="dialog__button" onclick=${cancel}>cancel</button>
        <button class="dialog__button dialog__button--go" onclick=${finish}>${simulated ? "finish" : "put on air"}</button>
      </div>`,
    ]);
  }

  #menus(): HTMLElement {
    const { mes } = this.#context;
    const feeds = feedsOf(this.#me.dsks ?? USUAL_DSKS);
    // (the feed chosen before stays if this ME has it)
    if (!feeds.some(({ id }) => id === this.#feed)) this.#feed = feeds[0].id;
    const chooseMe = (event: Event) => {
      this.#me = mes.find(({ name }) => name === (event.target as HTMLSelectElement).value)!;
      this.#draw();
    };
    const chooseFeed = (event: Event) => (this.#feed = (event.target as HTMLSelectElement).value);
    return html`<div class="wizard__where">The new outputs show
      <select class="routing__select" onchange=${chooseMe}>${mes.map((me) => html`<option value=${me.name} selected=${me === this.#me}>${me.name}</option>`)}</select>
      <select class="routing__select" onchange=${chooseFeed}>${feeds.map(({ id, label, description }) => html`<option value=${id} selected=${id === this.#feed}>${label}: ${description}</option>`)}</select>
    </div>`;
  }
}
