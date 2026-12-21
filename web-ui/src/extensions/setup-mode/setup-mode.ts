import type { ShowMode } from "../../generated/index.ts";
import type { Shared } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import "./setup-mode.css";

/**
 * Setup mode, one for the show and all its devices. Off (the start): Routing and the other screens of the installation are
 * only looked at. On: they can be changed, and every screen says so in the top bar; a tap there ends it.
 */
export const setupMode: Extension = {
  id: "setup-mode",
  activate({ show, window, subscriptions }) {
    const set = (mode: ShowMode) => show.change(MODE, mode, { do: "setMode", mode });
    const sign = html`<button class="setup-sign" title="outputs and settings can be changed: tap to lock them for the show" onclick=${() => set("show")}>SETUP MODE <b class="setup-sign__end">end</b></button>`;
    const note = html`<div class="setup-note">
      <span>Locked for the show: this changes what the outputs show.</span>
      <button class="setup-note__button" onclick=${() => set("setup")}>Setup mode</button>
    </div>`;
    let drawn: ShowMode | null = null;
    const draw = () => {
      const { mode } = show.state.show;
      if (mode === drawn) return;
      drawn = mode;
      sign.hidden = mode !== "setup";
      window.lockScreens(mode === "setup" ? null : note);
    };
    subscriptions.push(window.addTo("topbar", sign, 90), show.onDidChange(["show"], draw));
    draw();
  },
};

const MODE: Shared<ShowMode> = {
  key: "mode",
  of: (state) => state.show.mode,
  with: (state, mode) => ({ ...state, show: { ...state.show, mode } }),
};
