import type { ControlMenuItem } from "../../hosts/controls/controls.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import "./control-menu.css";

/** A control's menu: one button per entry, marked while it is on; a tap does it and closes the menu. */
export function controlMenu(items: readonly ControlMenuItem[], close: () => void): HTMLElement {
  const entry = ({ label, isOn, act }: ControlMenuItem) => {
    const tap = () => {
      act();
      close();
    };
    return html`<button class=${classes("control-menu__item", isOn && "control-menu__item--on")} aria-pressed=${String(isOn)} onclick=${tap}>${label}</button>`;
  };
  return html`<div class="control-menu">${items.map(entry)}</div>`;
}
