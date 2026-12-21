import type { ShowMode } from "../../generated/index.ts";
import type { Shared } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import "./setup-mode.css";

/**
 * Setup mode, one for the show and all its devices. Off (the start): Routing and the other screens of the installation are
 * only looked at. The switch for it is in the top bar, on those screens, and on every screen as long as it is on; it lights up when
 * somebody presses something locked.
 */
export const setupMode: Extension = {
  id: "setup-mode",
  activate({ show, window, subscriptions }) {
    const set = (mode: ShowMode) => show.change(MODE, mode, { do: "setMode", mode });
    const lock = lockSwitch((open) => set(open ? "setup" : "show"));
    let drawn: ShowMode | null = null;
    const draw = () => {
      const { mode } = show.state.show;
      lock.element.hidden = mode !== "setup" && !window.needsSetup;
      if (mode === drawn) return;
      drawn = mode;
      lock.show(mode === "setup");
      window.lockScreens(mode !== "setup");
    };
    subscriptions.push(window.addTo("topbar", lock.element, 95), window.onDidPressLocked(lock.lightUp), window.onDidChangeScreen(draw), show.onDidChange(["show"], draw));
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
