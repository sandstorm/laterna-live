import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import "./apc.css";

/** The APC in the menu, while one is connected: which ME and bank it plays. (Its faders are marked on the page's own.) */
export const apc: Extension = {
  id: "apc",
  activate({ show, window, subscriptions }) {
    const line = html`<div class="apc" hidden></div>`;
    const draw = () => {
      const { device, me, bank, firstColumn } = show.state.live.controller;
      line.hidden = !device;
      line.textContent = `APC · ${me} · bank ${bank + 1}${firstColumn ? ` · ${firstColumn + 1} to ${firstColumn + 8}` : ""}`;
    };
    subscriptions.push(window.addTo("menu", line, 40), show.onDidChange(["live"], draw));
    draw();
  },
};
