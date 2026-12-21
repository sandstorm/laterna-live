import type { Reply } from "../../generated/index.ts";
import type { Show } from "../../core/show/show.ts";
import { postJson } from "../../hosts/connection/connection.ts";
import { html, morphChildren } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import type { AppWindow } from "../../hosts/window/window.ts";
import { kept, keep } from "../../hosts/device-storage/device-storage.ts";
import { alarmLines, fadedToBlack, secondsToRetry, startNoteKey, wrongRate } from "./model/alarms.ts";
import "./alarms.css";

/** Where this device keeps the start note it has seen. */
const SEEN_NOTE = "alarms.seenStartNote";

/** What is wrong now (failed outputs, crashed scenes, no sound, a change that did not start): red at the right of the top bar, how many and the first;
 *  all of it, and what helps, in its flyout. */
export const alarms: Extension = {
  id: "alarms",
  activate({ show, window, subscriptions }) {
    const count = html`<b class="alarm__count"></b>`;
    const first = html`<span class="alarm__text"></span>`;
    const button = html`<button class="alarm opens" hidden onclick=${() => window.openFlyout(button, panel)}>${count}${first}</button>`;
    const panel = html`<div class="alarm-panel"></div>`;
    const retry = new Retry(window, () => draw());
    const draw = () => {
      const lines = alarmLines(show.state, isNoteSeen(show));
      button.hidden = lines.length === 0;
      count.textContent = lines.length > 1 ? `${lines.length}` : "";
      first.textContent = lines[0] ?? "";
      if (!lines.length && panel.isConnected) window.closeFlyout();
      morphChildren(panel, [html`<div>${lines.map((line) => html`<div class="alarm-panel__line">${line}</div>`)}</div>`, ...remedies(show, retry, draw)]);
    };
    subscriptions.push(window.addTo("topbar", button, 90), show.onDidChange(["show", "live", "sound"], draw));
    draw();
  },
};

function isNoteSeen(show: Show): boolean {
  const key = startNoteKey(show.state);
  return key === null || kept(SEEN_NOTE) === key;
}

/** The buttons for it: fade up, make the frame rates fit, try failed outputs now (with the countdown), the start note seen. */
function remedies(show: Show, retry: Retry, draw: () => void): HTMLElement[] {
  const black = fadedToBlack(show.state);
  const rate = wrongRate(show.state);
  const seconds = secondsToRetry(show.state);
  const button = (text: string, hint: string | null, act: () => void) => html`<button class="alarm-panel__button" title=${hint} onclick=${act}>${text}</button>`;
  const retryButton = button("try now", "an ME's DeckLink outputs restart together: black for about a second", () => void retry.now()) as HTMLButtonElement;
  retryButton.disabled = retry.running;
  return [
    ...(black === null ? [] : [button("fade up", null, () => show.send({ me: black, do: "fadeToBlack", on: false }))]),
    ...(rate === null ? [] : [
      button(`display → ${rate.fps} Hz`, "the output display goes black for a moment", () => show.send({ do: "displayRate", me: rate.me })),
      button(`show → ${rate.hz} fps`, 'until the switcher ends; for good: "frameRate" in show.json', () => show.send({ do: "showRate", me: rate.me })),
    ]),
    ...(seconds === null ? [] : [html`<span class="alarm-panel__countdown">${seconds > 0 ? `trying again in ${seconds} s` : "trying again now…"}</span>`, retryButton]),
    ...(isNoteSeen(show) ? [] : [button("seen", "the start note goes", () => {
      keep(SEEN_NOTE, startNoteKey(show.state));
      draw();
    })]),
  ];
}

/** Tries the failed outputs now, not after the wait. */
class Retry {
  readonly #window: AppWindow;
  readonly #changed: () => void;
  /** They are being tried (the button waits). */
  running = false;

  constructor(window: AppWindow, changed: () => void) {
    this.#window = window;
    this.#changed = changed;
  }

  async now(): Promise<void> {
    this.#set(true);
    try {
      const answer = await postJson<Reply>("/api/retry", null);
      if (!answer.ok) this.#window.showMessage(`not tried: ${answer.error}`);
    } catch {
      this.#window.showMessage("switcher not reachable");
    }
    this.#set(false);
  }

  #set(running: boolean): void {
    this.running = running;
    this.#changed();
  }
}
