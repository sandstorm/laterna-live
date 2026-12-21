import { classes, html } from "../../../hosts/dom/dom.ts";
import type { ShownSection } from "./shown-section.ts";
import "./output-list.css";

/** The outputs on the surface by their names: one that lies under another is chosen here. */
export function outputList(outputs: readonly ShownSection[], chosen: string | null, onChoose: (key: string) => void): HTMLElement {
  return html`<div class="output-list">${outputs.map(({ key, name, color }) => {
    const isChosen = key === chosen;
    return html`<button class=${classes("output-list__output", isChosen && "output-list__output--chosen")} style=${{ "--color": color }} aria-pressed=${String(isChosen)} onclick=${() => onChoose(key)}>${name}</button>`;
  })}</div>`;
}
