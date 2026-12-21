import type { CardPicture } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import "./card-picture.css";

/** A card's connectors: each with its label and what it shows below; the one asked about marked. */
export function cardPicture({ labels, below, current, clock }: CardPicture): HTMLElement {
  const plug = (label: string, shows: string, look: string) =>
    html`<div class=${`card-picture__connector ${look}`.trim()}><i class="card-picture__plug"></i><b class="card-picture__label">${label}</b><span class="card-picture__shows">${shows}</span></div>`;
  return html`<div class="card-picture">
    ${labels.map((label, k) => plug(label, below[k] || "", current === k ? "card-picture__connector--current" : ""))}
    ${clock ? plug("clock", "", "card-picture__connector--clock") : null}
  </div>`;
}
