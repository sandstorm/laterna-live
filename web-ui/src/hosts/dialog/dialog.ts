import type { Interruption } from "../../core/interruption/interruption.ts";
import { html } from "../dom/dom.ts";
import "./dialog.css";

/** Opens a dialog over the page, in `host`; it goes from there when it is closed. */
export function openDialog(host: HTMLElement, content: Node, name = ""): HTMLDialogElement {
  const dialog = html<HTMLDialogElement>`<dialog class=${`dialog ${name}`.trim()}>${content}</dialog>`;
  dialog.addEventListener("close", () => dialog.remove());
  host.append(dialog);
  dialog.showModal();
  return dialog;
}

/** Asks before a change that interrupts the show: what happens, and who is on air. False: cancelled, also by Esc or when the
 *  dialog is closed from outside. */
export function confirmInterruption(host: HTMLElement, { question, effects, onAir, confirm }: Interruption): Promise<boolean> {
  return new Promise((answer) => {
    const yes = () => {
      answer(true);
      dialog.close();
    };
    const dialog = openDialog(host, html`<div>
      <h3 class="dialog__title">${question}</h3>
      ${onAir.length ? html`<p class="dialog__on-air">ON AIR NOW: ${onAir.join(", ")}</p>` : null}
      <ul class="dialog__effects">${effects.map((effect) => html`<li class="dialog__effect">${effect}</li>`)}</ul>
      <div class="dialog__buttons">
        <button class="dialog__button" autofocus onclick=${() => dialog.close()}>Cancel</button>
        <button class="dialog__button dialog__button--go" onclick=${yes}>${confirm}</button>
      </div>
    </div>`);
    dialog.addEventListener("close", () => answer(false));
  });
}
