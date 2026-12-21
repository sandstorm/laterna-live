import type { Outputs, WizardAnswer, WizardItem, WizardScreen } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { sourceName, titleOf } from "../model/outputs/names.ts";
import type { Plan } from "../model/plan/plan.ts";
import { cardPicture } from "./card-picture.ts";

export interface WizardActions {
  /** The show ends it, and puts back what it took off air. */
  cancel(): void;
  /** Closes it after its end. */
  close(): void;
}

/** The outputs the wizard takes the card from. */
export function cardsOffAir({ routes }: Plan, info: Outputs): string[] {
  return routes.filter(({ decklink }) => decklink !== undefined).map((route) => `${titleOf(route, info).name} (${sourceName(route)})`);
}

export function firstPage({ isSimulated, offAir }: { isSimulated: boolean; offAir: string[] }, start: () => void, cancel: () => void): HTMLElement {
  return html`<div>
    <h3 class="dialog__title">DeckLink setup</h3>
    <p class="wizard__text">Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.</p>
    ${isSimulated ? warning("A simulated card: nothing of the show changes.") : null}
    ${offAir.length ? warning(`Off air until it ends: ${offAir.join(", ")}. If you cancel, they come back as they are now.`) : null}
    <div class="dialog__buttons">
      <button class="dialog__button" onclick=${cancel}>cancel</button>
      <button class="dialog__button dialog__button--go" onclick=${start}>${offAir.length ? "take them off air and start" : "start"}</button>
    </div>
  </div>`;
}

export function waitingPage({ cancel }: WizardActions): HTMLElement {
  return html`<div><h3 class="wizard__prompt">One moment…</h3><div class="dialog__buttons"><button class="dialog__button" onclick=${cancel}>cancel</button></div></div>`;
}

/** Done, or why it ended. */
export function endPage(ok: boolean, text: string, { close }: WizardActions): HTMLElement {
  return html`<div>
    <h3 class="wizard__prompt">${ok ? "Done" : "DeckLink setup ended"}</h3>
    ${ok ? html`<p class="wizard__text">${text}</p>` : warning(text)}
    <div class="dialog__buttons"><button class="dialog__button" onclick=${close}>close</button></div>
  </div>`;
}

/** A question: what it is about, the connectors, the choices (the likely one marked), ←/→ between connectors. */
export function questionPage(question: WizardScreen, answer: (given: WizardAnswer) => void, { cancel }: WizardActions): HTMLElement {
  const go = (to: "left" | "right", label: string) => html`<button class="dialog__button" onclick=${() => answer({ go: to })}>${label}</button>`;
  return html`<div>
    <div class="wizard__step">${question.step}</div>
    ${question.text.filter(Boolean).map((text) => html`<p class="wizard__text">${text}</p>`)}
    ${question.notes.map(warning)}
    ${question.pic ? cardPicture(question.pic) : null}
    <h3 class="wizard__prompt">${question.prompt}</h3>
    <div class="wizard__choices">${question.items.map((item, k) => choice(item, k === question.initial, () => answer({ pick: k })))}</div>
    <div class="dialog__buttons">
      ${question.arrows ? [go("left", "← connector"), go("right", "connector →")] : null}
      <button class="dialog__button" onclick=${cancel}>cancel</button>
    </div>
  </div>`;
}

function choice(item: WizardItem, isLikely: boolean, choose: () => void): HTMLElement {
  const why = item.disabled ?? item.hint;
  return html`<button class=${classes("wizard__choice", isLikely && "wizard__choice--likely")} disabled=${!!item.disabled} onclick=${choose}>
    ${item.label}${why ? html`<small class="wizard__why">${why}</small>` : null}
  </button>`;
}

export function warning(text: string): HTMLElement {
  return html`<p class="wizard__text wizard__text--warning">${text}</p>`;
}
