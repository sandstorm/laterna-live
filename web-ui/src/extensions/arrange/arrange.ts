import { Disposable } from "../../core/disposable/disposable.ts";
import { saveArrangement } from "../../core/arrangement/arrangement.ts";
import { sortedJson } from "../../core/json/json.ts";
import type { Show } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SETUP } from "../../hosts/window/window.ts";
import { ArrangeView } from "./arrange-view.ts";
import { withReset } from "./model/arrange-edits.ts";

const SCREEN = "scenes";
/** How long RESET waits for the second tap (ms). */
const ASKS_MS = 4000;

/** The screen "Scenes" of Setup: every bank of the ME at once, scenes dragged into place, banks named. */
export const arrange: Extension = {
  id: "arrange",
  activate({ show, window, subscriptions }) {
    const reset = new ResetButton(show, () => draw());
    let drawnFrom = "";
    const draw = () => {
      if (window.screen !== SCREEN || view.isBusy) return;
      const from = whatItIsDrawnFrom(show, reset.asks);
      if (from === drawnFrom) return;
      drawnFrom = from;
      view.draw();
    };
    const drawAgain = () => {
      drawnFrom = "";
      draw();
    };
    const view: ArrangeView = new ArrangeView(show, { reset: () => reset.build(), dragEnded: drawAgain });
    // (what came in while a name was typed; the name itself is saved a moment after the field is left)
    view.element.addEventListener("focusout", () => setTimeout(draw, 300));
    subscriptions.push(
      window.registerScreen({ id: SCREEN, title: "Scenes", group: SETUP, hint: "every bank at once: scenes dragged into place, banks named", order: 10, element: view.element, takesShowKeys: true }),
      show.onDidChange(["show", "live"], draw),
      window.onDidChangeScreen(draw),
      new Disposable(() => reset.dispose()),
    );
    draw();
  },
};

/** RESET asks once more: an arrangement made by hand is gone after it. */
class ResetButton {
  readonly #show: Show;
  readonly #changed: () => void;
  #forgets: ReturnType<typeof setTimeout> | undefined;
  /** It was tapped once: a second tap resets. */
  asks = false;

  constructor(show: Show, changed: () => void) {
    this.#show = show;
    this.#changed = changed;
  }

  build(): HTMLElement {
    const { name } = this.#show.activeMe;
    return this.asks
      ? html`<button class="arrange__reset arrange__reset--sure" onclick=${() => this.#press()}>REALLY RESET?<small class="arrange__reset-note">the banks of ${name} are arranged anew, group by group</small></button>`
      : html`<button class="arrange__reset" onclick=${() => this.#press()}>RESET<small class="arrange__reset-note">put ALL patches into the banks</small></button>`;
  }

  dispose(): void {
    clearTimeout(this.#forgets);
  }

  #press(): void {
    clearTimeout(this.#forgets);
    if (this.asks) saveArrangement(this.#show, withReset(this.#show.state, this.#show.activeMe));
    else this.#forgets = setTimeout(() => this.#ask(false), ASKS_MS);
    this.#ask(!this.asks);
  }

  #ask(asks: boolean): void {
    this.asks = asks;
    this.#changed();
  }
}

function whatItIsDrawnFrom({ state, activeMe }: Show, resetAsks: boolean): string {
  const { arrangement, groups, selected, activeMe: index, scenes } = state.show;
  const looks = scenes.map((scene) => [scene.id, scene.name, scene.thumbnail, scene.look, scene.group]);
  return sortedJson([index, activeMe.name, activeMe.bank, activeMe.dsks.length, resetAsks, selected, arrangement, groups, looks]);
}
