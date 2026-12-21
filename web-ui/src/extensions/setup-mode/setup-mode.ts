import type { ShowMode } from "../../generated/index.ts";
import type { Shared } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import "./setup-mode.css";

/**
 * Setup mode, one for the show and all its devices. Off (the start): Routing and the other screens of the installation are
 * only looked at, under a switch that lights up when somebody presses something there. On: they can be changed, and every
 * screen says so in the top bar; a tap there ends it.
 */
export const setupMode: Extension = {
  id: "setup-mode",
  activate({ show, window, subscriptions }) {
    const set = (mode: ShowMode) => show.change(MODE, mode, { do: "setMode", mode });
    const sign = html`<button class="setup-sign" title="outputs and settings can be changed: tap to lock them for the show" onclick=${() => set("show")}>SETUP MODE <b class="setup-sign__end">end</b></button>`;
    const lock = lockSwitch((open) => set(open ? "setup" : "show"));
    window.setLockNote(html`<div class="setup-note">${lock.element}<span>This changes what the outputs show.</span></div>`);
    let drawn: ShowMode | null = null;
    const draw = () => {
      const { mode } = show.state.show;
      if (mode === drawn) return;
      drawn = mode;
      sign.hidden = mode !== "setup";
      lock.show(mode === "setup");
      window.lockScreens(mode !== "setup");
    };
    subscriptions.push(window.addTo("topbar", sign, 90), window.onDidPressLocked(lock.lightUp), show.onDidChange(["show"], draw));
    draw();
  },
};

/** Lock | Unlock, with a thumb on the one that holds. */
function lockSwitch(change: (open: boolean) => void) {
  let isOpen = false;
  const element = html`<button class="lock-switch" role="switch" aria-label="Unlock" onclick=${() => change(!isOpen)}>
    <span class="lock-switch__side">Lock</span>
    <span class="lock-switch__side lock-switch__side--unlock">Unlock</span>
  </button>`;
  const dark = () => element.classList.remove("lock-switch--wanted");
  element.addEventListener("animationend", dark);
  return {
    element,
    show(open: boolean): void {
      isOpen = open;
      element.classList.toggle("lock-switch--open", open);
      element.setAttribute("aria-checked", String(open));
      dark();
    },
    /** Somebody pressed what is locked: here it opens. */
    lightUp(): void {
      dark();
      // (the animation begins anew only after the style without it was worked out)
      void element.offsetWidth;
      element.classList.add("lock-switch--wanted");
    },
  };
}

const MODE: Shared<ShowMode> = {
  key: "mode",
  of: (state) => state.show.mode,
  with: (state, mode) => ({ ...state, show: { ...state.show, mode } }),
};
