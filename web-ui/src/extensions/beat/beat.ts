import type { BeatPage } from "../../generated/index.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { onPress } from "../../hosts/widgets/widgets.ts";
import { BeatPanel } from "./beat-panel.ts";
import { BeatClock } from "./model/beat-clock.ts";
import { hearsNothing } from "./model/beat-words.ts";
import "./beat.css";

/** Sound and tempo: a button in the top bar (does sound come in, the bar's beats, the tempo), TAP over CUT, and the rest in
 *  the button's flyout. */
export const beat: Extension = {
  id: "beat",
  activate({ show, window, subscriptions }) {
    const button = beatButton();
    const panel = new BeatPanel((command) => show.send(command));
    const drawPanel = () => {
      if (panel.element.isConnected) panel.show(show.state.live.beat);
    };
    const open = () => {
      const flyout = window.openFlyout(button.element, panel.element);
      if (!flyout) return;
      // (the show then sends the sound inputs)
      show.send({ do: "findInputs" });
      drawPanel();
      flyout.place();
    };
    button.element.onclick = open;
    const tap = html`<button class="side-button tap-button" title="Tap: tempo · hold: auto">TAP</button>`;
    tapButton(tap, { tap: () => show.send({ do: "tap" }), hold: () => show.send({ do: "autoTempo", on: true }) });
    const draw = () => {
      button.show(show.state.live.beat);
      drawPanel();
    };
    subscriptions.push(window.addTo("topbar", button.element, 20), window.addTo("side", tap, 60), show.onDidChange(["live"], draw), button);
    draw();
  },
};

/** How long TAP is held for "auto" (ms). */
const HOLD_MS = 600;

/** A tap counts when the finger comes down (the tempo is in that moment); held, the tempo follows the sound again. */
function tapButton(button: HTMLElement, act: { tap: () => void; hold: () => void }): void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(timer);
    button.classList.remove("tap-button--holding");
  };
  onPress(button, act.tap);
  // (only a finger or the mouse holds it)
  button.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    button.classList.add("tap-button--holding");
    timer = setTimeout(() => {
      letGo();
      act.hold();
    }, HOLD_MS);
  });
  for (const name of ["pointerup", "pointercancel", "pointerleave"]) button.addEventListener(name, letGo);
}

/** Bass, mid and highs, small; the four dots of the bar, lit one after the other; the tempo. */
function beatButton() {
  const levels = html`<span class="beat-button__levels"><i class="beat-button__level"></i><i class="beat-button__level"></i><i class="beat-button__level"></i></span>`;
  const dots = Array.from({ length: 4 }, () => html`<i class="beat-button__dot"></i>`);
  const tempo = html`<span class="beat-button__tempo"></span>`;
  const element = html`<button class="beat-button opens" title="tempo, sound input, level, attack and release">
    ${levels}<span class="beat-button__dots">${dots}</span>${tempo}<small class="beat-button__unit">BPM</small>
  </button>`;
  const clock = new BeatClock();
  const show = (now: BeatPage) => {
    clock.tell(now, performance.now());
    tempo.textContent = now.bpm == null ? "–" : now.bpm.toFixed(1);
    // (no sound where the tempo should come from it: to be seen without opening the flyout)
    tempo.classList.toggle("beat-button__tempo--deaf", now.auto && !now.fromSong && hearsNothing(now));
    [...levels.children].forEach((bar, k) => ((bar as HTMLElement).style.height = `${Math.round(now.levels[k] * 100)}%`));
  };
  let frame = 0;
  const tick = () => {
    const lit = clock.litBeat(performance.now());
    dots.forEach((dot, k) => dot.classList.toggle("beat-button__dot--lit", k === lit));
    frame = requestAnimationFrame(tick);
  };
  tick();
  return { element, show, dispose: () => cancelAnimationFrame(frame) };
}
