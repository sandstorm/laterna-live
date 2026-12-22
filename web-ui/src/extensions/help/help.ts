import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { openHelp, type HelpDevice } from "./help-dialog.ts";
import "./help.css";

/** The controllers' help: a drawing of each and what its parts do. In the menu, and as the actions `help.apc` and
 *  `help.speedEditor`. */
export const help: Extension = {
  id: "help",
  activate({ window, actions, subscriptions }) {
    const devices: { action: string; device: HelpDevice; label: string }[] = [
      { action: "help.apc", device: "apc", label: "APC help" },
      { action: "help.speedEditor", device: "speed-editor", label: "Speed Editor help" },
    ];
    const open = (action: string) => {
      window.closeFlyout();
      actions.run(action);
    };
    const buttons = devices.map(({ action, label }) => html`<button class="help-buttons__button" onclick=${() => open(action)}>${label}</button>`);
    subscriptions.push(
      window.addTo("menu", html`<div class="help-buttons">${buttons}</div>`, 60),
      ...devices.map(({ action, device }) => actions.register(action, () => openHelp(device))),
    );
  },
};
