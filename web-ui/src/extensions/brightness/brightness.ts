import type { FaderView, Me } from "../../generated/index.ts";
import { keep, kept } from "../../hosts/device-storage/device-storage.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { Fader } from "../../hosts/fader/fader.ts";
import "./brightness.css";

/** At most this often a value goes out while it is dragged (ms); the last one always. */
const SEND_EVERY_MS = 50;
/** The APC's fader for it. */
const APC_FADER = 9;
/** What this device keeps the fader's job under. */
const KEPT = "cn-master-fader";

/** What the fader at the right of the desk moves: the transition bar (as the APC's last fader), or the ME's brightness (the
 *  APC's with Shift). */
type Job = "bar" | "bright";

/** The fader at the right of the desk: the active ME's transition bar, or its brightness; a switch over it chooses. */
export const brightness: Extension = {
  id: "brightness",
  activate({ show, window, subscriptions }) {
    let job: Job = kept(KEPT) === "bright" ? "bright" : "bar";
    const sendBright = throttled((level: number) => show.sendToMe({ do: "brightness", brightness: level }));
    const sendBar = throttled((position: number) => show.sendToMe({ do: "transitionBar", position }));
    const value = html`<span class="control__value"></span>`;
    const dragged = (level: number) => {
      if (job === "bright") {
        writeBright(level);
        sendBright(level);
      } else {
        sendBar(level);
      }
    };
    const fader = new Fader({ min: 0, max: 1, value: 0, onValue: dragged });
    const switchTo = (next: Job) => {
      job = next;
      keep(KEPT, next);
      draw();
    };
    const choice = (to: Job, label: string, hint: string) =>
      html`<button class=${classes("master-fader__job", `master-fader__job--${to}`)} title=${hint} onclick=${() => switchTo(to)}>${label}</button>`;
    const jobs = html`<div class="master-fader__jobs">${choice("bar", "T-BAR", "Transition")}${choice("bright", "BRIGHT", "Brightness")}</div>`;
    const element = html`<div class="control control--vertical brightness master-fader">${jobs}${value}${fader.element}${fader.number}</div>`;
    const writeBright = (level: number) => {
      value.textContent = `${Math.round(level * 100)}%`;
      element.classList.toggle("brightness--dimmed", level < 0.995);
    };
    // where the APC's fader was: when it moves, the switch follows what it moves (with Shift the brightness)
    let apcWas: number | null = null;
    function followApc(apc: FaderView | null): void {
      const at = apc?.hardware ?? null;
      if (apc && at !== null && apcWas !== null && at !== apcWas) {
        const moves = apcJob(apc);
        if (moves !== job) {
          job = moves;
          keep(KEPT, moves);
        }
      }
      apcWas = at;
    }
    function draw(): void {
      const me = show.activeMe;
      const { controller } = show.state.live;
      const apc = controller.device ? (controller.faders[APC_FADER - 1] ?? null) : null;
      followApc(apc);
      for (const button of jobs.children) button.classList.toggle("master-fader__job--on", button.classList.contains(`master-fader__job--${job}`));
      element.title = job === "bar" ? "" : "dims everything this ME sends out (not the multiview)";
      fader.mark(apc, APC_FADER);
      if (fader.held) return;
      if (job === "bright") {
        fader.show(me.brightness);
        writeBright(me.brightness);
      } else {
        fader.show(barNow(me));
        value.textContent = me.transitionPosition == null ? "" : `${Math.round(me.transitionPosition * 100)}%`;
        element.classList.remove("brightness--dimmed");
      }
    }
    subscriptions.push(window.addTo("desk", element, 90), show.onDidChange(["show", "live"], draw));
    draw();
  },
};

/** What the APC's fader moves now (its label says: "transition", or "brightness" with Shift). */
export function apcJob(apc: Pick<FaderView, "label">): Job {
  return apc.label === "transition" ? "bar" : "bright";
}

/** Where the transition bar stands: where it rests, or as far as a transition mixes from there. */
export function barNow({ barRest, transitionPosition }: Pick<Me, "barRest" | "transitionPosition">): number {
  const mix = transitionPosition ?? 0;
  return barRest > 0.5 ? 1 - mix : mix;
}

/** Sends what it is given, not more often than every `SEND_EVERY_MS`; the last one always. */
function throttled(send: (value: number) => void): (value: number) => void {
  let sentAt = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (value) => {
    const now = () => {
      sentAt = Date.now();
      send(value);
    };
    clearTimeout(timer);
    const wait = SEND_EVERY_MS - (Date.now() - sentAt);
    if (wait <= 0) now();
    else timer = setTimeout(now, wait);
  };
}
