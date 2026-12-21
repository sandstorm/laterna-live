import type { Show } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { Fader } from "../../hosts/fader/fader.ts";
import "./brightness.css";

/** At most this often the brightness goes out while it is dragged (ms). */
const SEND_EVERY_MS = 50;
/** The APC's fader for it. */
const APC_FADER = 9;

/** The active ME's brightness: the fader at the right of the desk. */
export const brightness: Extension = {
  id: "brightness",
  activate({ show, window, subscriptions }) {
    const send = brightnessSender(show);
    const value = html`<span class="control__value"></span>`;
    const write = (level: number) => {
      value.textContent = `${Math.round(level * 100)}%`;
      element.classList.toggle("brightness--dimmed", level < 0.995);
    };
    const dragged = (level: number) => {
      write(level);
      send(level);
    };
    const fader = new Fader({ min: 0, max: 1, value: show.activeMe.brightness, onValue: dragged });
    const element = html`<div class="control control--vertical brightness" title="dims everything this ME sends out (not the multiview)">
      <b class="control__name">bright</b>${value}${fader.element}${fader.number}
    </div>`;
    const draw = () => {
      const { surface } = show.state.live;
      fader.mark(surface.device ? (surface.faders[APC_FADER - 1] ?? null) : null, APC_FADER);
      if (fader.held) return;
      fader.show(show.activeMe.brightness);
      write(show.activeMe.brightness);
    };
    subscriptions.push(window.addTo("desk", element, 90), show.onDidChange(["show", "live"], draw));
    draw();
  },
};

/** Sends the brightness it is given, not more often than every `SEND_EVERY_MS`; the last one always. */
function brightnessSender(show: Show): (level: number) => void {
  let sentAt = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (level) => {
    const send = () => {
      sentAt = Date.now();
      show.sendToMe({ do: "brightness", brightness: level });
    };
    clearTimeout(timer);
    const wait = SEND_EVERY_MS - (Date.now() - sentAt);
    if (wait <= 0) send();
    else timer = setTimeout(send, wait);
  };
}
